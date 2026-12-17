//! Error type shared by every launchyard module.

use std::io;
use std::path::{Path, PathBuf};

use crate::model::ExitCode;

/// Convenient result alias used across the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong inside launchyard.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The caller supplied a value that cannot be used (bad name, unknown genre, ...).
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// A file system operation failed for a specific path.
    #[error("{}: {source}", .path.display())]
    Io {
        /// Path the operation was acting on.
        path: PathBuf,
        /// Underlying I/O error.
        source: io::Error,
    },

    /// A component pack is malformed or incomplete.
    #[error("pack error: {0}")]
    Pack(String),

    /// A template could not be rendered.
    #[error("template error: {0}")]
    Template(String),

    /// The uniqueness registry could not be read, written or updated.
    #[error("registry error: {0}")]
    Registry(String),

    /// An external program (`git`, `gh`, `cargo`) is missing or failed.
    #[error("command failed: {0}")]
    Command(String),

    /// The generator could not produce a project that is unique in name and code.
    #[error("could not produce a unique project: {0}")]
    Exhausted(String),

    /// JSON (de)serialization failed.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

impl Error {
    /// Wrap an [`io::Error`] together with the path it concerns.
    pub fn io(path: impl AsRef<Path>, source: io::Error) -> Self {
        Self::Io {
            path: path.as_ref().to_path_buf(),
            source,
        }
    }

    /// Shorthand for [`Error::InvalidInput`].
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidInput(message.into())
    }

    /// Process exit code that best describes this error.
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Self::InvalidInput(_) | Self::Pack(_) | Self::Template(_) => ExitCode::InvalidInput,
            _ => ExitCode::Error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_input_maps_to_exit_code_two() {
        assert_eq!(Error::invalid("x").exit_code(), ExitCode::InvalidInput);
        assert_eq!(Error::Command("x".into()).exit_code(), ExitCode::Error);
    }

    #[test]
    fn io_error_message_includes_path() {
        let err = Error::io("a/b.txt", io::Error::other("boom"));
        assert!(err.to_string().contains("a/b.txt"));
    }
}
