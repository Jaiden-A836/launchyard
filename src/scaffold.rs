//! Release essentials for any project: README, LICENSE, `.gitignore`, changelog,
//! CI workflow and launch scripts.
//!
//! [`ensure_essentials`] only creates what is missing and never touches an
//! existing file, so it is safe to run on a project that is already in progress.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;

use crate::error::{Error, Result};
use crate::fsutil;
use crate::launchers::{self, LaunchCommand};
use crate::license;
use crate::model::OsTarget;
use crate::process;

/// Kind of project found in a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectKind {
    /// Has a `Cargo.toml`.
    Rust,
    /// Has `pyproject.toml`, `setup.py`, `requirements.txt` or a top-level `.py` file.
    Python,
    /// Has a `package.json`.
    Node,
    /// Anything else.
    Generic,
}

impl ProjectKind {
    /// Detect the kind of the project in `dir`.
    pub fn detect(dir: &Path) -> Self {
        let has = |name: &str| dir.join(name).is_file();
        if has("Cargo.toml") {
            Self::Rust
        } else if has("package.json") {
            Self::Node
        } else if has("pyproject.toml")
            || has("setup.py")
            || has("requirements.txt")
            || has_top_level_python(dir)
        {
            Self::Python
        } else {
            Self::Generic
        }
    }
}

fn has_top_level_python(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .any(|e| e.path().extension().is_some_and(|ext| ext == "py"))
        })
        .unwrap_or(false)
}

/// Inputs for [`ensure_essentials`].
#[derive(Debug, Clone)]
pub struct ScaffoldOptions {
    /// Project name used in README and license text.
    pub name: String,
    /// One paragraph describing the project.
    pub description: String,
    /// Copyright holder; defaults to `git config user.name`, then to "The <name> authors".
    pub author: Option<String>,
    /// Launchers to create.
    pub os_target: OsTarget,
}

impl ScaffoldOptions {
    /// Options with the folder name as project name and no description.
    pub fn for_dir(dir: &Path) -> Self {
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "project".to_owned());
        Self {
            name,
            description: String::new(),
            author: None,
            os_target: OsTarget::All,
        }
    }
}

/// Files created and files that were already present.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ScaffoldReport {
    /// Detected project kind.
    pub kind: Option<ProjectKind>,
    /// Files this call created.
    pub created: Vec<String>,
    /// Files that already existed and were left alone.
    pub already_present: Vec<String>,
}

/// Create any missing README, LICENSE, `.gitignore`, changelog, CI workflow and launchers.
pub fn ensure_essentials(dir: &Path, options: &ScaffoldOptions) -> Result<ScaffoldReport> {
    if !dir.is_dir() {
        return Err(Error::invalid(format!(
            "project directory not found: {}",
            dir.display()
        )));
    }
    let kind = ProjectKind::detect(dir);
    let holder = options
        .author
        .clone()
        .or_else(git_user_name)
        .unwrap_or_else(|| format!("The {} authors", options.name));
    let nl = options.os_target.newline();

    let mut report = ScaffoldReport {
        kind: Some(kind),
        ..ScaffoldReport::default()
    };

    let mut files: Vec<(&str, String)> = vec![
        ("README.md", readme(kind, options)),
        ("LICENSE", license::mit(fsutil::current_year(), &holder)),
        (".gitignore", gitignore(kind).to_owned()),
        ("CHANGELOG.md", changelog()),
    ];
    if let Some(workflow) = ci_workflow(kind) {
        files.push((".github/workflows/ci.yml", workflow.to_owned()));
    }
    for (relative, content) in files {
        let target = dir.join(relative);
        if target.exists() {
            report.already_present.push(relative.to_owned());
        } else {
            fsutil::write_text(&target, &content, nl, false)?;
            report.created.push(relative.to_owned());
        }
    }

    let command = match kind {
        ProjectKind::Rust => Some(LaunchCommand::Cargo),
        ProjectKind::Python => python_entry(dir).map(|entry| LaunchCommand::Python { entry }),
        ProjectKind::Node | ProjectKind::Generic => None,
    };
    if let Some(command) = command {
        for (script, wanted) in [
            ("run.bat", options.os_target.includes_windows()),
            ("run.sh", options.os_target.includes_posix()),
        ] {
            if wanted && dir.join(script).exists() {
                report.already_present.push(script.to_owned());
            }
        }
        if let Some(target) = missing_launcher_target(dir, options.os_target) {
            for path in launchers::emit(dir, &command, target)? {
                report.created.push(relative_name(dir, &path));
            }
        }
    }
    Ok(report)
}

/// Narrow the requested target to the launchers that do not exist yet.
fn missing_launcher_target(dir: &Path, target: OsTarget) -> Option<OsTarget> {
    let need_windows = target.includes_windows() && !dir.join("run.bat").exists();
    let need_posix = target.includes_posix() && !dir.join("run.sh").exists();
    match (need_windows, need_posix) {
        (true, true) => Some(OsTarget::All),
        (true, false) => Some(OsTarget::Windows),
        (false, true) => Some(OsTarget::Linux),
        (false, false) => None,
    }
}

fn relative_name(dir: &Path, path: &Path) -> String {
    path.strip_prefix(dir)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

fn python_entry(dir: &Path) -> Option<String> {
    ["main.py", "app.py", "cli.py"]
        .iter()
        .find(|name| dir.join(name).is_file())
        .map(|name| (*name).to_owned())
}

fn git_user_name() -> Option<String> {
    let out = process::run(
        "git",
        &["config", "user.name"],
        Path::new("."),
        Duration::from_secs(5),
    )
    .ok()?;
    let name = out.stdout.trim();
    (out.success() && !name.is_empty()).then(|| name.to_owned())
}

fn readme(kind: ProjectKind, options: &ScaffoldOptions) -> String {
    let (install, usage) = match kind {
        ProjectKind::Rust => ("cargo build --release", "cargo run --release -- --help"),
        ProjectKind::Python => (
            "python3 -m pip install -r requirements.txt",
            "python3 main.py --help",
        ),
        ProjectKind::Node => ("npm install", "npm start"),
        ProjectKind::Generic => ("See the project files.", "See the project files."),
    };
    let description = if options.description.is_empty() {
        String::new()
    } else {
        format!("{}\n\n", options.description)
    };
    format!(
        "# {name}\n\n{description}## Install\n\n```bash\n{install}\n```\n\n## Usage\n\n```bash\n{usage}\n```\n\n## License\n\nMIT, see [LICENSE](LICENSE).\n",
        name = options.name
    )
}

fn changelog() -> String {
    "# Changelog\n\nAll notable changes to this project are recorded here.\nThe format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).\n\n## [Unreleased]\n".to_owned()
}

fn gitignore(kind: ProjectKind) -> &'static str {
    match kind {
        ProjectKind::Rust => "/target\n.DS_Store\n*.swp\n.env\n",
        ProjectKind::Python => {
            "__pycache__/\n*.pyc\n.venv/\ndist/\nbuild/\n*.egg-info/\n.DS_Store\n.env\n"
        }
        ProjectKind::Node => "node_modules/\ndist/\n.DS_Store\n.env\n",
        ProjectKind::Generic => ".DS_Store\n.env\n",
    }
}

fn ci_workflow(kind: ProjectKind) -> Option<&'static str> {
    match kind {
        ProjectKind::Rust => Some(RUST_CI),
        ProjectKind::Python => Some(PYTHON_CI),
        ProjectKind::Node => Some(NODE_CI),
        ProjectKind::Generic => None,
    }
}

const RUST_CI: &str = "name: CI

on:
  push:
    branches: [main]
  pull_request:

jobs:
  test:
    strategy:
      fail-fast: false
      matrix:
        os: [ubuntu-latest, macos-latest, windows-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - run: cargo fmt --check
      - run: cargo clippy --all-targets -- -D warnings
      - run: cargo test
";

const PYTHON_CI: &str = "name: CI

on:
  push:
    branches: [main]
  pull_request:

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-python@v5
        with:
          python-version: \"3.12\"
      - run: python -m compileall -q .
";

const NODE_CI: &str = "name: CI

on:
  push:
    branches: [main]
  pull_request:

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 22
      - run: npm ci
      - run: npm test --if-present
";

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn options() -> ScaffoldOptions {
        ScaffoldOptions {
            name: "demo".into(),
            description: "A demo project.".into(),
            author: Some("Demo Author".into()),
            os_target: OsTarget::All,
        }
    }

    #[test]
    fn detects_project_kinds() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(ProjectKind::detect(dir.path()), ProjectKind::Generic);
        fs::write(dir.path().join("main.py"), "").unwrap();
        assert_eq!(ProjectKind::detect(dir.path()), ProjectKind::Python);
        fs::write(dir.path().join("package.json"), "{}").unwrap();
        assert_eq!(ProjectKind::detect(dir.path()), ProjectKind::Node);
        fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        assert_eq!(ProjectKind::detect(dir.path()), ProjectKind::Rust);
    }

    #[test]
    fn creates_all_essentials_for_a_rust_project() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"demo\"\n",
        )
        .unwrap();
        let report = ensure_essentials(dir.path(), &options()).unwrap();
        for file in [
            "README.md",
            "LICENSE",
            ".gitignore",
            "CHANGELOG.md",
            ".github/workflows/ci.yml",
            "run.sh",
            "run.bat",
        ] {
            assert!(dir.path().join(file).is_file(), "{file} missing");
            assert!(
                report.created.iter().any(|c| c == file),
                "{file} not reported"
            );
        }
        let license = fs::read_to_string(dir.path().join("LICENSE")).unwrap();
        assert!(license.contains("Demo Author"));
    }

    #[test]
    fn never_overwrites_existing_files() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        fs::write(dir.path().join("README.md"), "mine").unwrap();
        fs::write(dir.path().join("run.sh"), "mine").unwrap();
        let report = ensure_essentials(dir.path(), &options()).unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join("README.md")).unwrap(),
            "mine"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("run.sh")).unwrap(),
            "mine"
        );
        assert!(report.already_present.contains(&"README.md".to_owned()));
        assert!(report.already_present.contains(&"run.sh".to_owned()));
        assert!(report.created.contains(&"run.bat".to_owned()));
    }

    #[test]
    fn second_run_creates_nothing() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        ensure_essentials(dir.path(), &options()).unwrap();
        let again = ensure_essentials(dir.path(), &options()).unwrap();
        assert!(again.created.is_empty());
    }

    #[test]
    fn missing_directory_is_invalid_input() {
        let err = ensure_essentials(Path::new("/definitely/not/here"), &options()).unwrap_err();
        assert!(matches!(err, Error::InvalidInput(_)));
    }
}
