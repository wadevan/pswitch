use std::process::Stdio;

use pswitch_core::daemon;

pub async fn run(foreground: bool) {
    if let Err(e) = run_inner(foreground).await {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

async fn run_inner(foreground: bool) -> Result<(), Box<dyn std::error::Error>> {
    daemon::ensure_not_running()?;

    // Ensure config dir exists
    pswitch_core::paths::config_dir()?;

    // Find the proxy binary relative to the current executable
    let exe = std::env::current_exe()?;
    let proxy_path = exe.parent().unwrap().join("pswitch-proxy");

    if !proxy_path.exists() {
        return Err(format!(
            "Proxy binary not found at {}. Did you build the workspace?",
            proxy_path.display()
        )
        .into());
    }

    if foreground {
        println!("Starting pswitch daemon in foreground...");
        let status = std::process::Command::new(&proxy_path)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()?;

        if !status.success() {
            return Err(format!("Daemon exited with status: {status}").into());
        }
    } else {
        let log_path = pswitch_core::paths::daemon_log_path()?;

        // Double-fork to fully detach from the controlling terminal.
        //
        // Flow: parent → fork1 (intermediate) → setsid → fork2 (daemon)
        // The intermediate child exits immediately, so the daemon is
        // reparented to init and lives in its own session (no SIGHUP).
        let log_path_clone = log_path.clone();
        let proxy_path_clone = proxy_path.clone();

        match unsafe { nix::unistd::fork()? } {
            nix::unistd::ForkResult::Parent { .. } => {
                // Parent: wait for intermediate child to finish spawning daemon
                std::thread::sleep(std::time::Duration::from_millis(200));
                println!("Daemon started.");
                println!("Log file: {}", log_path.display());
            }
            nix::unistd::ForkResult::Child => {
                // Intermediate child: create new session, then fork again
                let _ = nix::unistd::setsid();

                match unsafe { nix::unistd::fork()? } {
                    nix::unistd::ForkResult::Parent { .. } => {
                        // Intermediate child exits — daemon is reparented to init
                        std::process::exit(0);
                    }
                    nix::unistd::ForkResult::Child => {
                        // Actual daemon process: redirect stdio and exec proxy
                        let log_file = std::fs::File::create(&log_path_clone);
                        let log_file_append = std::fs::OpenOptions::new()
                            .append(true)
                            .create(true)
                            .open(&log_path_clone);

                        let stdout_stdio = match log_file {
                            Ok(f) => Stdio::from(f),
                            Err(_) => Stdio::null(),
                        };
                        let stderr_stdio = match log_file_append {
                            Ok(f) => Stdio::from(f),
                            Err(_) => Stdio::null(),
                        };

                        let _ = std::process::Command::new(&proxy_path_clone)
                            .stdin(Stdio::null())
                            .stdout(stdout_stdio)
                            .stderr(stderr_stdio)
                            .spawn();

                        std::process::exit(0);
                    }
                }
            }
        }
    }

    Ok(())
}
