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

        let child = std::process::Command::new(&proxy_path)
            .stdin(Stdio::null())
            .stdout(Stdio::from(
                std::fs::File::create(&log_path)?,
            ))
            .stderr(Stdio::from(
                std::fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(&log_path)?,
            ))
            .spawn()?;

        let pid = child.id();
        println!("Daemon started (PID {pid})");
        println!("Log file: {}", log_path.display());
    }

    Ok(())
}
