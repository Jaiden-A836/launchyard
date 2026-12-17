//! Running external programs with a timeout and captured output.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};

/// Result of an external command.
#[derive(Debug, Clone)]
pub struct CommandOutput {
    /// Exit status code, `None` if the process was killed or terminated by a signal.
    pub code: Option<i32>,
    /// Captured standard output (lossy UTF-8).
    pub stdout: String,
    /// Captured standard error (lossy UTF-8).
    pub stderr: String,
    /// Whether the command was killed for exceeding its time limit.
    pub timed_out: bool,
}

impl CommandOutput {
    /// `true` when the program exited with status zero.
    pub fn success(&self) -> bool {
        self.code == Some(0) && !self.timed_out
    }
}

/// Run `program args...` in `cwd`, killing it after `timeout`.
///
/// No shell is involved, so arguments are never re-parsed.
pub fn run(program: &str, args: &[&str], cwd: &Path, timeout: Duration) -> Result<CommandOutput> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::Command(format!("cannot start '{program}': {e}")))?;

    let stdout_reader = child.stdout.take().map(spawn_reader);
    let stderr_reader = child.stderr.take().map(spawn_reader);

    let started = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() >= timeout => {
                timed_out = true;
                // The process may already have exited between the checks.
                child.kill().ok();
                break child.wait().ok();
            }
            Ok(None) => thread::sleep(Duration::from_millis(15)),
            Err(e) => return Err(Error::Command(format!("waiting for '{program}': {e}"))),
        }
    };

    Ok(CommandOutput {
        code: status.and_then(|s| s.code()),
        stdout: join_reader(stdout_reader),
        stderr: join_reader(stderr_reader),
        timed_out,
    })
}

/// Whether `program` can be started (it answers `--version`).
pub fn is_available(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn spawn_reader<R: Read + Send + 'static>(mut source: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buffer = Vec::new();
        // A read error only truncates the captured text.
        source.read_to_end(&mut buffer).ok();
        buffer
    })
}

fn join_reader(handle: Option<thread::JoinHandle<Vec<u8>>>) -> String {
    handle
        .and_then(|h| h.join().ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

/// First `max` characters of `text`, trimmed, with an ellipsis when cut.
pub fn preview(text: &str, max: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max {
        trimmed.to_owned()
    } else {
        let cut: String = trimmed.chars().take(max).collect();
        format!("{cut}...")
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn captures_output_and_status() {
        let out = run(
            "sh",
            &["-c", "echo hi; echo oops >&2; exit 3"],
            Path::new("."),
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(out.code, Some(3));
        assert_eq!(out.stdout.trim(), "hi");
        assert_eq!(out.stderr.trim(), "oops");
        assert!(!out.success());
    }

    #[test]
    fn kills_slow_commands() {
        let out = run(
            "sh",
            &["-c", "sleep 5"],
            Path::new("."),
            Duration::from_millis(100),
        )
        .unwrap();
        assert!(out.timed_out);
        assert!(!out.success());
    }

    #[test]
    fn missing_program_is_an_error() {
        assert!(run(
            "definitely-not-a-program-xyz",
            &[],
            Path::new("."),
            Duration::from_secs(1)
        )
        .is_err());
        assert!(!is_available("definitely-not-a-program-xyz"));
    }

    #[test]
    fn preview_truncates() {
        assert_eq!(preview("  abcdef ", 3), "abc...");
        assert_eq!(preview("ab", 3), "ab");
    }
}
