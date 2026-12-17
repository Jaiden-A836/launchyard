//! Core data types: OS targets, exit codes, component choices and project specs.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Error;

/// Operating system a project should ship launch scripts for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OsTarget {
    /// Windows (`run.bat`, CRLF line endings).
    Windows,
    /// macOS (`run.sh`).
    Macos,
    /// Linux (`run.sh`).
    Linux,
    /// Every supported system.
    #[default]
    All,
}

impl OsTarget {
    /// Whether launchers for Windows are wanted.
    pub fn includes_windows(self) -> bool {
        matches!(self, Self::Windows | Self::All)
    }

    /// Whether POSIX shell launchers are wanted.
    pub fn includes_posix(self) -> bool {
        matches!(self, Self::Macos | Self::Linux | Self::All)
    }

    /// Line ending used for general text files for this target.
    pub fn newline(self) -> &'static str {
        match self {
            Self::Windows => "\r\n",
            _ => "\n",
        }
    }
}

impl fmt::Display for OsTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Windows => "windows",
            Self::Macos => "macos",
            Self::Linux => "linux",
            Self::All => "all",
        })
    }
}

impl FromStr for OsTarget {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "windows" => Ok(Self::Windows),
            "macos" => Ok(Self::Macos),
            "linux" => Ok(Self::Linux),
            "all" => Ok(Self::All),
            other => Err(Error::invalid(format!(
                "unknown OS target '{other}' (expected windows, macos, linux or all)"
            ))),
        }
    }
}

/// Process exit codes used by the command line tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ExitCode {
    /// Everything worked.
    Ok = 0,
    /// Unexpected failure.
    Error = 1,
    /// The request itself was invalid.
    InvalidInput = 2,
    /// A project check ran and found problems.
    CheckFailed = 3,
}

impl From<ExitCode> for i32 {
    fn from(code: ExitCode) -> Self {
        code as u8 as i32
    }
}

/// One concrete component chosen for a slot of a genre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Component {
    /// Slot the component fills, such as `movement` or `storage`.
    pub slot: String,
    /// Stable identifier, also the name of the snippet file.
    pub id: String,
    /// Human readable name.
    pub name: String,
    /// One line description.
    pub desc: String,
    /// Additional catalog data (theme colours and similar).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, Value>,
}

/// Everything needed to render one project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectSpec {
    /// Display name, for example `Amber Orbit`.
    pub title: String,
    /// Crate and folder name in kebab case, for example `amber-orbit`.
    pub slug: String,
    /// Genre key from the pack.
    pub genre: String,
    /// Seed that produced the choices.
    pub seed: u64,
    /// Launcher targets.
    pub os_target: OsTarget,
    /// Language of the generated project.
    pub language: String,
    /// Chosen component per slot.
    pub components: BTreeMap<String, Component>,
    /// Numeric tunables sampled from the genre's parameter ranges.
    pub params: BTreeMap<String, i64>,
    /// Repository description (at most 350 characters).
    pub description: String,
}

impl ProjectSpec {
    /// Stable text key made of the chosen component ids, used to spot repeated combinations.
    pub fn signature(&self) -> String {
        let parts: Vec<String> = self
            .components
            .values()
            .map(|c| format!("{}={}", c.slot, c.id))
            .collect();
        format!("{}:{}", self.genre, parts.join("+"))
    }

    /// Crate name usable in Rust paths (`amber-orbit` becomes `amber_orbit`).
    pub fn snake(&self) -> String {
        self.slug.replace('-', "_")
    }
}

/// Stable JSON envelope printed by every CLI command.
#[derive(Debug, Clone, Serialize)]
pub struct CommandResult {
    /// Command name.
    pub command: String,
    /// Whether the command succeeded.
    pub ok: bool,
    /// Numeric exit code.
    pub exit_code: i32,
    /// One line summary.
    pub summary: String,
    /// Command specific payload.
    pub data: Value,
}

impl CommandResult {
    /// Build a result from its parts.
    pub fn new(
        command: &str,
        ok: bool,
        exit_code: ExitCode,
        summary: impl Into<String>,
        data: Value,
    ) -> Self {
        Self {
            command: command.to_owned(),
            ok,
            exit_code: exit_code.into(),
            summary: summary.into(),
            data,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_target_round_trips_through_strings() {
        for target in [
            OsTarget::Windows,
            OsTarget::Macos,
            OsTarget::Linux,
            OsTarget::All,
        ] {
            assert_eq!(target.to_string().parse::<OsTarget>().unwrap(), target);
        }
        assert!("beos".parse::<OsTarget>().is_err());
    }

    #[test]
    fn windows_uses_crlf() {
        assert_eq!(OsTarget::Windows.newline(), "\r\n");
        assert_eq!(OsTarget::All.newline(), "\n");
    }

    #[test]
    fn exit_codes_have_stable_values() {
        assert_eq!(i32::from(ExitCode::Ok), 0);
        assert_eq!(i32::from(ExitCode::CheckFailed), 3);
    }
}
