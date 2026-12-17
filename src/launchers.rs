//! Operating system launch scripts (`run.sh`, `run.bat`).

use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::fsutil;
use crate::model::OsTarget;

/// What a launcher starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchCommand {
    /// `cargo run --release` for the project in the launcher's folder.
    Cargo,
    /// A Python script next to the launcher.
    Python {
        /// Script file name.
        entry: String,
    },
}

/// Write launch scripts for `target` into `dir` and return the created paths.
///
/// Existing scripts are overwritten; callers that must preserve user files should
/// check for them first (see [`crate::scaffold::ensure_essentials`]).
pub fn emit(dir: &Path, command: &LaunchCommand, target: OsTarget) -> Result<Vec<PathBuf>> {
    let mut created = Vec::new();

    if target.includes_windows() {
        let path = dir.join("run.bat");
        fsutil::write_text(&path, &windows_script(command), "\r\n", false)?;
        created.push(path);
    }
    if target.includes_posix() {
        let path = dir.join("run.sh");
        fsutil::write_text(&path, &posix_script(command), "\n", true)?;
        created.push(path);
    }
    Ok(created)
}

fn posix_script(command: &LaunchCommand) -> String {
    let run = match command {
        LaunchCommand::Cargo => "exec cargo run --release --quiet -- \"$@\"".to_owned(),
        LaunchCommand::Python { entry } => format!("exec python3 \"{entry}\" \"$@\""),
    };
    format!(
        "#!/usr/bin/env bash\nset -euo pipefail\ncd \"$(dirname \"${{BASH_SOURCE[0]}}\")\"\n{run}\n"
    )
}

fn windows_script(command: &LaunchCommand) -> String {
    let run = match command {
        LaunchCommand::Cargo => "cargo run --release --quiet -- %*".to_owned(),
        LaunchCommand::Python { entry } => format!("python \"{entry}\" %*"),
    };
    format!("@echo off\nsetlocal\ncd /d \"%~dp0\"\n{run}\nendlocal\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn all_targets_create_both_scripts() {
        let dir = tempfile::tempdir().unwrap();
        let created = emit(dir.path(), &LaunchCommand::Cargo, OsTarget::All).unwrap();
        assert_eq!(created.len(), 2);
        let bat = fs::read_to_string(dir.path().join("run.bat")).unwrap();
        assert!(bat.contains("\r\n") && bat.contains("cargo run"));
        let sh = fs::read_to_string(dir.path().join("run.sh")).unwrap();
        assert!(sh.starts_with("#!/usr/bin/env bash\n"));
    }

    #[test]
    fn single_target_creates_one_script() {
        let dir = tempfile::tempdir().unwrap();
        let created = emit(
            dir.path(),
            &LaunchCommand::Python {
                entry: "main.py".into(),
            },
            OsTarget::Windows,
        )
        .unwrap();
        assert_eq!(created, vec![dir.path().join("run.bat")]);
        assert!(!dir.path().join("run.sh").exists());
    }
}
