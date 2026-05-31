use nix::sys::signal::Signal;
use nix::unistd::Pid;

use crate::error::{PswitchError, Result};
use crate::paths;

/// Read the daemon PID from the PID file. Returns `Ok(None)` if the file does
/// not exist.
pub fn read_pid() -> Result<Option<u32>> {
    let path = paths::daemon_pid_path()?;
    if !path.exists() {
        return Ok(None);
    }
    let content = std::fs::read_to_string(&path)?;
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let pid: u32 = trimmed
        .parse()
        .map_err(|_| PswitchError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("invalid PID file content: {}", trimmed),
        )))?;
    Ok(Some(pid))
}

/// Write the current process PID to the PID file.
pub fn write_pid() -> Result<()> {
    let path = paths::daemon_pid_path()?;
    let pid = std::process::id();
    std::fs::write(&path, pid.to_string())?;
    Ok(())
}

/// Remove the PID file.
pub fn remove_pid() -> Result<()> {
    let path = paths::daemon_pid_path()?;
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    Ok(())
}

/// Check if the daemon process is running by sending signal 0.
/// If the PID file is stale (process no longer exists), cleans it up and
/// returns `Ok(false)`.
pub fn is_running() -> Result<bool> {
    let Some(pid) = read_pid()? else {
        return Ok(false);
    };
    let pid = Pid::from_raw(pid as i32);
    match nix::sys::signal::kill(pid, None) {
        Ok(()) => Ok(true),
        Err(nix::errno::Errno::ESRCH) => {
            // Process doesn't exist — clean up stale PID file.
            let _ = remove_pid();
            Ok(false)
        }
        Err(e) => Err(PswitchError::Io(std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("failed to signal process {}: {}", pid, e),
        ))),
    }
}

/// Ensure no daemon is currently running. Returns an error if one is.
pub fn ensure_not_running() -> Result<()> {
    if is_running()? {
        let pid = read_pid()?.unwrap();
        return Err(PswitchError::DaemonAlreadyRunning { pid });
    }
    Ok(())
}

/// Stop the daemon by sending SIGTERM.
pub fn stop_daemon() -> Result<()> {
    let Some(pid) = read_pid()? else {
        return Err(PswitchError::DaemonNotRunning);
    };
    let pid = Pid::from_raw(pid as i32);
    nix::sys::signal::kill(pid, Some(Signal::SIGTERM)).map_err(|e| {
        PswitchError::Io(std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("failed to send SIGTERM to process {}: {}", pid, e),
        ))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Mutex to serialize tests that touch the shared PID file.
    static PID_LOCK: Mutex<()> = Mutex::new(());

    fn cleanup_pid_file() {
        let _ = remove_pid();
    }

    #[test]
    fn read_pid_missing_file() {
        let _guard = PID_LOCK.lock().unwrap();
        cleanup_pid_file();
        let result = read_pid().unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn write_and_read_pid() {
        let _guard = PID_LOCK.lock().unwrap();
        cleanup_pid_file();
        write_pid().unwrap();
        let pid = read_pid().unwrap();
        assert!(pid.is_some());
        assert_eq!(pid.unwrap(), std::process::id());
        cleanup_pid_file();
    }

    #[test]
    fn is_running_current_process() {
        let _guard = PID_LOCK.lock().unwrap();
        cleanup_pid_file();
        // Write our own PID so the process definitely exists.
        write_pid().unwrap();
        assert!(is_running().unwrap());
        cleanup_pid_file();
    }

    #[test]
    fn remove_pid_cleans_up() {
        let _guard = PID_LOCK.lock().unwrap();
        cleanup_pid_file();
        write_pid().unwrap();
        assert!(read_pid().unwrap().is_some());
        remove_pid().unwrap();
        assert!(read_pid().unwrap().is_none());
        // Double-remove should be fine (idempotent).
        remove_pid().unwrap();
    }
}
