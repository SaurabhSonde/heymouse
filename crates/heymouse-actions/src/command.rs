//! Running a command bound to a button.

use std::io;
use std::process::{Command, Stdio};

/// Runs `command` with `sh -c`, as the user the service runs as, without
/// waiting for it to finish.
///
/// The command comes from the user's own settings. Its output is thrown
/// away and it gets no input. A background thread waits for it to exit so
/// it doesn't linger as a zombie process.
pub fn spawn_command(command: &str) -> io::Result<()> {
    if command.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the command is empty",
        ));
    }
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(command)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::Builder::new()
        .name("heymouse-command".into())
        .spawn(move || {
            let _ = child.wait();
        })?;
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn runs_a_command() {
        let dir = std::env::temp_dir().join(format!("heymouse-cmd-{}", std::process::id()));
        let _ = std::fs::remove_file(&dir);
        spawn_command(&format!("touch '{}'", dir.display())).unwrap();
        for _ in 0..100 {
            if dir.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(dir.exists());
        std::fs::remove_file(&dir).unwrap();
    }

    #[test]
    fn rejects_empty() {
        assert_eq!(
            spawn_command("  ").unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
