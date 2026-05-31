use pswitch_core::daemon;

pub fn run() {
    if let Err(e) = run_inner() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner() -> Result<(), Box<dyn std::error::Error>> {
    if !daemon::is_running()? {
        println!("Daemon is not running.");
        return Ok(());
    }

    daemon::stop_daemon()?;

    // Give the process a moment to shut down
    std::thread::sleep(std::time::Duration::from_millis(100));

    // Clean up PID file
    daemon::remove_pid()?;

    println!("Daemon stopped.");
    Ok(())
}
