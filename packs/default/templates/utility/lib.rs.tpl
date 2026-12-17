//! @@title@@ inspects a folder and can tidy it, from a browser window or the terminal.
//!
//! The job is "@@slot.core.name@@" (@@slot.core.desc@@) and results are handled
//! by "@@slot.pipeline.name@@" (@@slot.pipeline.desc@@). Nothing on disk changes
//! unless [`Options::apply`] is set.

@@platform.rust_guard@@

pub mod app;
pub mod gui;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Findings listed in a report before the rest is only counted.
pub const NOTES_LIMIT: usize = @@param.notes_limit@@;
/// Longest file name stem produced when renaming.
pub const NAME_MAX: usize = @@param.name_max@@;
/// How often the folder is polled for changes after applying.
pub const POLL_TICKS: usize = @@param.poll_ticks@@;

/// One planned or reported step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Move a file to another folder.
    Move {
        /// Current location.
        from: PathBuf,
        /// New location.
        to: PathBuf,
    },
    /// Rename a file inside its folder.
    Rename {
        /// Current location.
        from: PathBuf,
        /// New location.
        to: PathBuf,
    },
    /// A finding that needs no file change.
    Note(String),
}

/// Settings of one run.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Carry out the planned file changes instead of only reporting them.
    pub apply: bool,
    /// Text put in front of renamed files.
    pub prefix: String,
}

/// What a run found and did.
#[derive(Debug, Clone, Default)]
pub struct Report {
    /// Files looked at.
    pub scanned: usize,
    /// Planned steps and findings.
    pub actions: Vec<Action>,
    /// Named counters, for example per category.
    pub counts: BTreeMap<String, u64>,
    /// File changes that were carried out.
    pub applied: usize,
    /// Differences seen in the folder while polling.
    pub changes: Vec<String>,
}

impl Report {
    fn count(&mut self, key: &str, by: u64) {
        *self.counts.entry(key.to_owned()).or_insert(0) += by;
    }
}

/// Regular files directly inside `dir`, sorted by name.
fn files_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            files.push(entry.path());
        }
    }
    files.sort();
    Ok(files)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// One line of text for a step.
pub fn format_action(action: &Action) -> String {
    match action {
        Action::Move { from, to } => format!("move {} -> {}", file_name(from), to.display()),
        Action::Rename { from, to } => format!("rename {} -> {}", file_name(from), file_name(to)),
        Action::Note(text) => format!("note {text}"),
    }
}

/// Carry out every move and rename in the report.
fn apply_actions(report: &mut Report) -> io::Result<()> {
    for action in &report.actions {
        let (from, to) = match action {
            Action::Move { from, to } | Action::Rename { from, to } => (from, to),
            Action::Note(_) => continue,
        };
        if to.exists() && !same_file_name_ignoring_case(from, to) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{} already exists", to.display()),
            ));
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(from, to)?;
        report.applied += 1;
    }
    Ok(())
}

fn same_file_name_ignoring_case(a: &Path, b: &Path) -> bool {
    a.parent() == b.parent() && file_name(a).eq_ignore_ascii_case(&file_name(b))
}

/// Analyse `root` and, when `options.apply` is set, carry out the result.
pub fn run(root: &Path, options: &Options) -> io::Result<Report> {
    let mut report = analyze(root, options)?;
    execute(root, &mut report, options)?;
    Ok(report)
}

@@> core@@

@@> pipeline@@

/// Write a few sample files into `dir` so the tool can be tried safely.
pub fn create_samples(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::write(dir.join("Holiday Photo.PNG"), b"png")?;
    fs::write(dir.join("notes.txt"), "remember WARN levels\n")?;
    fs::write(dir.join("Report Final.PDF"), b"pdf")?;
    fs::write(dir.join("server.log"), "INFO started\nERROR disk full\nWARN slow response\n")?;
    fs::write(dir.join("main.rs"), "fn main() {}\n")?;
    Ok(())
}

/// Run on sample files inside `dir` and check the outcome; used by `--smoke`.
pub fn smoke(dir: &Path) -> io::Result<String> {
    let samples = dir.join("samples");
    create_samples(&samples)?;
    let options = Options {
        apply: true,
        prefix: "demo".into(),
    };
    let report = run(&samples, &options)?;
    if report.scanned == 0 || report.actions.is_empty() {
        return Err(io::Error::other("self check found nothing to do"));
    }
    Ok(format!(
        "scanned={} actions={} applied={}",
        report.scanned,
        report.actions.len(),
        report.applied
    ))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("@@slug@@-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    fn listing(dir: &Path) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        let mut pending = vec![dir.to_path_buf()];
        while let Some(current) = pending.pop() {
            for entry in fs::read_dir(&current).expect("readable") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    names.insert(path.strip_prefix(dir).expect("inside").display().to_string());
                }
            }
        }
        names
    }

    #[test]
    fn preview_never_touches_the_folder() {
        let dir = scratch("preview");
        create_samples(&dir).expect("samples");
        let before = listing(&dir);
        let report = run(&dir, &Options::default()).expect("runs");
        assert_eq!(listing(&dir), before);
        assert_eq!(report.applied, 0);
        assert!(report.scanned > 0);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn applying_twice_is_safe() {
        let dir = scratch("twice");
        create_samples(&dir).expect("samples");
        let options = Options {
            apply: true,
            prefix: "demo".into(),
        };
        run(&dir, &options).expect("first run");
        run(&dir, &options).expect("second run");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn empty_folders_give_empty_reports() {
        let dir = scratch("empty");
        let report = run(&dir, &Options::default()).expect("runs");
        assert_eq!(report.scanned, 0);
        assert!(report.actions.is_empty());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn missing_folders_are_errors() {
        assert!(run(Path::new("/definitely/not/here"), &Options::default()).is_err());
    }

    #[test]
    fn rendering_mentions_every_counter() {
        let dir = scratch("render");
        create_samples(&dir).expect("samples");
        let report = run(&dir, &Options::default()).expect("runs");
        let text = render(&report);
        for key in report.counts.keys() {
            assert!(text.contains(key.as_str()), "{key} missing from report");
        }
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn smoke_check_passes() {
        let dir = scratch("smoke");
        assert!(smoke(&dir).is_ok());
        fs::remove_dir_all(dir).ok();
    }
}
