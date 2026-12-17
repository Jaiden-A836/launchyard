//! Bridge from a command line program to a local desktop shell.
//!
//! Rust's standard library has no GUI toolkit, so the shell is a tiny web page
//! served from `127.0.0.1` and opened in the default browser. It is generated as
//! `examples/desktop_shell.rs`, depends on nothing, and does not change the
//! project's own binary or manifest.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, Result};
use crate::fsutil;
use crate::names;
use crate::template::{self, Context};

const SHELL_TEMPLATE: &str = include_str!("../assets/desktop_shell.rs.tpl");

/// Where the shell was written.
#[derive(Debug, Clone, Serialize)]
pub struct BridgeReport {
    /// Project folder.
    pub project_dir: PathBuf,
    /// Binary the shell runs.
    pub wrapped_binary: String,
    /// Generated source file.
    pub shell: PathBuf,
}

/// Name of the project's binary: the first `[[bin]]` entry, else the package name.
pub fn binary_name(project_dir: &Path) -> Result<String> {
    let manifest_path = project_dir.join("Cargo.toml");
    let text = fs::read_to_string(&manifest_path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::invalid(format!(
                "no Cargo.toml in {} (the desktop shell supports Rust projects)",
                project_dir.display()
            ))
        } else {
            Error::io(&manifest_path, e)
        }
    })?;
    let manifest: toml::Value = text
        .parse()
        .map_err(|e| Error::invalid(format!("{}: {e}", manifest_path.display())))?;
    let from_bin = manifest
        .get("bin")
        .and_then(toml::Value::as_array)
        .and_then(|bins| bins.first())
        .and_then(|bin| bin.get("name"))
        .and_then(toml::Value::as_str);
    let from_package = manifest
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str);
    from_bin
        .or(from_package)
        .map(str::to_owned)
        .ok_or_else(|| Error::invalid("Cargo.toml has no package name"))
}

/// Write `examples/desktop_shell.rs` for the project in `project_dir`.
///
/// `bin` overrides the binary name found in `Cargo.toml`. Fails if the shell
/// already exists so a customised copy is never replaced.
pub fn add_desktop_shell(project_dir: &Path, bin: Option<&str>) -> Result<BridgeReport> {
    if !project_dir.is_dir() {
        return Err(Error::invalid(format!(
            "project directory not found: {}",
            project_dir.display()
        )));
    }
    let bin = match bin {
        Some(name) => name.to_owned(),
        None => binary_name(project_dir)?,
    };
    names::validate(&bin)?;

    let shell = project_dir.join("examples").join("desktop_shell.rs");
    if shell.exists() {
        return Err(Error::invalid(format!(
            "{} already exists",
            shell.display()
        )));
    }
    let mut ctx = Context::new();
    ctx.set("bin", &bin);
    ctx.set("title", names::title(&bin));
    let source = template::render(SHELL_TEMPLATE, &ctx)?;
    let source = crate::render::format_rust(&source).unwrap_or(source);
    fsutil::write_text(&shell, &source, "\n", false)?;
    Ok(BridgeReport {
        project_dir: project_dir.to_path_buf(),
        wrapped_binary: bin,
        shell,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(manifest: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Cargo.toml"), manifest).unwrap();
        dir
    }

    #[test]
    fn reads_package_and_bin_names() {
        let dir = project("[package]\nname = \"amber-orbit\"\n");
        assert_eq!(binary_name(dir.path()).unwrap(), "amber-orbit");
        let dir = project(
            "[package]\nname = \"lib-name\"\n[[bin]]\nname = \"tool\"\npath = \"src/main.rs\"\n",
        );
        assert_eq!(binary_name(dir.path()).unwrap(), "tool");
    }

    #[test]
    fn writes_the_shell_once() {
        let dir = project("[package]\nname = \"amber-orbit\"\n");
        let report = add_desktop_shell(dir.path(), None).unwrap();
        let source = fs::read_to_string(&report.shell).unwrap();
        assert!(source.contains("\"amber-orbit\"") && source.contains("Amber Orbit"));
        assert!(add_desktop_shell(dir.path(), None).is_err());
    }

    #[test]
    fn non_rust_projects_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let err = add_desktop_shell(dir.path(), None).unwrap_err();
        assert!(matches!(err, Error::InvalidInput(_)));
    }
}
