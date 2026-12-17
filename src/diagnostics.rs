//! Project health checks: release essentials, portability and secret scans,
//! and (for Rust projects) build, test and smoke runs.
//!
//! Static checks work on any project; build, test and smoke steps are available
//! for Rust (`cargo`) and Python (`python3`) projects.

use std::fs;
use std::path::Path;
use std::time::Duration;

use serde::Serialize;

use crate::fsutil;
use crate::process::{self, CommandOutput};
use crate::scaffold::ProjectKind;

/// How serious an issue is. Only errors fail a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// The project is broken or unsafe to publish.
    Error,
    /// Worth fixing before a release.
    Warning,
}

/// One finding.
#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    /// Severity.
    pub severity: Severity,
    /// Stable machine readable code such as `BUILD_FAILED`.
    pub code: String,
    /// Human readable explanation.
    pub message: String,
    /// File the finding concerns, if any.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
}

/// What [`audit`] should run.
#[derive(Debug, Clone)]
pub struct AuditOptions {
    /// Compile the project (`cargo check --all-targets` or `compileall`).
    pub build: bool,
    /// Run the project's test suite (Rust only).
    pub tests: bool,
    /// Run the entry point with `--smoke` and expect exit status 0.
    pub smoke: bool,
    /// Time limit for each external command.
    pub timeout: Duration,
}

impl Default for AuditOptions {
    fn default() -> Self {
        Self {
            build: true,
            tests: false,
            smoke: true,
            timeout: Duration::from_secs(600),
        }
    }
}

/// Result of [`audit`].
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// Folder that was checked.
    pub project_dir: String,
    /// Detected project kind.
    pub kind: Option<ProjectKind>,
    /// `true` when no error was found.
    pub passed: bool,
    /// Build result, `None` when not run.
    pub build_ok: Option<bool>,
    /// Test result, `None` when not run.
    pub tests_ok: Option<bool>,
    /// Smoke run result, `None` when not run.
    pub smoke_ok: Option<bool>,
    /// First part of the smoke run's standard output.
    pub stdout_preview: String,
    /// First part of the last failing command's error output.
    pub stderr_preview: String,
    /// Everything found.
    pub issues: Vec<Issue>,
}

impl Report {
    fn push(&mut self, severity: Severity, code: &str, message: impl Into<String>, file: &str) {
        self.issues.push(Issue {
            severity,
            code: code.to_owned(),
            message: message.into(),
            file: file.to_owned(),
        });
    }
}

const SCANNED_EXTENSIONS: &[&str] = &["rs", "py", "js", "ts", "json", "toml", "sh", "yml", "yaml"];
const SECRET_PREFIXES: &[(&str, usize)] = &[
    ("ghp_", 30),
    ("gho_", 30),
    ("ghs_", 30),
    ("github_pat_", 30),
    ("AKIA", 16),
    ("sk-ant-", 20),
    ("xoxb-", 20),
    ("xoxp-", 20),
];
const POSIX_ROOTS: &[&str] = &["/usr/", "/etc/", "/home/", "/var/", "/Users/"];

/// Check the project in `dir`.
pub fn audit(dir: &Path, options: &AuditOptions) -> Report {
    let mut report = Report {
        project_dir: dir.display().to_string(),
        kind: None,
        passed: false,
        build_ok: None,
        tests_ok: None,
        smoke_ok: None,
        stdout_preview: String::new(),
        stderr_preview: String::new(),
        issues: Vec::new(),
    };
    if !dir.is_dir() {
        report.push(
            Severity::Error,
            "NO_DIR",
            "project directory does not exist",
            "",
        );
        return report;
    }
    let kind = ProjectKind::detect(dir);
    report.kind = Some(kind);

    check_essentials(dir, kind, &mut report);
    if kind == ProjectKind::Rust {
        check_cargo_manifest(dir, &mut report);
    }
    scan_sources(dir, &mut report);
    run_dynamic_checks(dir, kind, options, &mut report);

    report.passed = !report.issues.iter().any(|i| i.severity == Severity::Error);
    report
}

fn check_essentials(dir: &Path, kind: ProjectKind, report: &mut Report) {
    for (file, code) in [
        ("README.md", "MISSING_README"),
        ("LICENSE", "MISSING_LICENSE"),
        (".gitignore", "MISSING_GITIGNORE"),
    ] {
        if !dir.join(file).is_file() {
            report.push(
                Severity::Warning,
                code,
                format!("{file} is missing (run scaffold)"),
                file,
            );
        }
    }
    if kind != ProjectKind::Generic && !dir.join(".github/workflows").is_dir() {
        report.push(
            Severity::Warning,
            "MISSING_CI",
            "no CI workflow found (run scaffold)",
            ".github/workflows",
        );
    }
    if dir.join(".env").is_file() {
        report.push(
            Severity::Warning,
            "ENV_FILE_PRESENT",
            ".env exists; make sure it is never committed",
            ".env",
        );
    }
}

fn check_cargo_manifest(dir: &Path, report: &mut Report) {
    let path = dir.join("Cargo.toml");
    let manifest = match fs::read_to_string(&path).map(|text| text.parse::<toml::Value>()) {
        Ok(Ok(value)) => value,
        Ok(Err(err)) => {
            report.push(
                Severity::Error,
                "MANIFEST_INVALID",
                format!("Cargo.toml does not parse: {err}"),
                "Cargo.toml",
            );
            return;
        }
        Err(err) => {
            report.push(
                Severity::Error,
                "MANIFEST_UNREADABLE",
                format!("cannot read Cargo.toml: {err}"),
                "Cargo.toml",
            );
            return;
        }
    };
    let package = manifest.get("package");
    for key in ["description", "license"] {
        let present = package.and_then(|p| p.get(key)).is_some();
        let has_workspace = manifest.get("workspace").is_some() && package.is_none();
        if !present && !has_workspace {
            report.push(
                Severity::Warning,
                "MANIFEST_INCOMPLETE",
                format!("Cargo.toml has no package {key}"),
                "Cargo.toml",
            );
        }
    }
}

fn scan_sources(dir: &Path, report: &mut Report) {
    let files = match fsutil::list_files(dir) {
        Ok(files) => files,
        Err(err) => {
            report.push(
                Severity::Warning,
                "SCAN_FAILED",
                format!("could not list files: {err}"),
                "",
            );
            return;
        }
    };
    for relative in files {
        let scanned = relative
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .is_some_and(|e| SCANNED_EXTENSIONS.contains(&e.as_str()));
        if !scanned {
            continue;
        }
        let Ok(source) = fs::read_to_string(dir.join(&relative)) else {
            continue;
        };
        let name = relative.to_string_lossy().replace('\\', "/");
        if has_windows_path(&source) {
            report.push(
                Severity::Warning,
                "HARDCODED_WIN_PATH",
                "hardcoded Windows drive path",
                &name,
            );
        }
        if has_posix_path(&source) {
            report.push(
                Severity::Warning,
                "HARDCODED_POSIX_PATH",
                "hardcoded absolute POSIX path",
                &name,
            );
        }
        if let Some(what) = find_secret(&source) {
            report.push(
                Severity::Error,
                "SECRET_FOUND",
                format!("possible secret in source ({what})"),
                &name,
            );
        }
    }
}

/// A quote, a drive letter, then `:\` or `:\\`.
fn has_windows_path(source: &str) -> bool {
    let bytes = source.as_bytes();
    bytes.windows(4).any(|w| {
        (w[0] == b'"' || w[0] == b'\'')
            && w[1].is_ascii_alphabetic()
            && w[2] == b':'
            && w[3] == b'\\'
    })
}

fn has_posix_path(source: &str) -> bool {
    ['"', '\''].iter().any(|quote| {
        POSIX_ROOTS
            .iter()
            .any(|root| source.contains(&format!("{quote}{root}")))
    })
}

fn find_secret(source: &str) -> Option<&'static str> {
    if source.contains("-----BEGIN") && source.contains("PRIVATE KEY-----") {
        return Some("private key");
    }
    for (prefix, min_len) in SECRET_PREFIXES {
        let mut rest = source;
        while let Some(at) = rest.find(prefix) {
            let after = &rest[at + prefix.len()..];
            let run = after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .count();
            if run >= *min_len {
                return Some("access token");
            }
            rest = after;
        }
    }
    None
}

fn run_dynamic_checks(dir: &Path, kind: ProjectKind, options: &AuditOptions, report: &mut Report) {
    if let Ok(manifest) = crate::factory::read_manifest(dir) {
        let target = manifest.spec.os_target;
        if !target.runs_here() {
            report.push(
                Severity::Warning,
                "PLATFORM_SKIPPED",
                format!(
                    "built for {} only; not built or run on this system",
                    target.support_label().trim_end_matches(" only")
                ),
                "",
            );
            return;
        }
    }
    match kind {
        ProjectKind::Rust => {
            if options.build {
                let out = run_step(
                    dir,
                    "cargo",
                    &["check", "--quiet", "--all-targets"],
                    options.timeout,
                );
                report.build_ok = Some(record(report, out, "BUILD_FAILED", "cargo check failed"));
            }
            if options.tests && report.build_ok != Some(false) {
                let out = run_step(dir, "cargo", &["test", "--quiet"], options.timeout);
                report.tests_ok = Some(record(report, out, "TESTS_FAILED", "cargo test failed"));
            }
            if options.smoke && report.build_ok != Some(false) {
                let out = run_step(
                    dir,
                    "cargo",
                    &["run", "--quiet", "--", "--smoke"],
                    options.timeout,
                );
                report.smoke_ok = Some(record_smoke(report, out));
            }
        }
        ProjectKind::Python => {
            if options.build {
                let out = run_step(
                    dir,
                    "python3",
                    &["-m", "compileall", "-q", "."],
                    options.timeout,
                );
                report.build_ok = Some(record(
                    report,
                    out,
                    "BUILD_FAILED",
                    "python compile check failed",
                ));
            }
            if options.tests && report.build_ok != Some(false) && dir.join("tests").is_dir() {
                let out = run_step(
                    dir,
                    "python3",
                    &["-m", "unittest", "discover", "-s", "tests", "-q"],
                    options.timeout,
                );
                report.tests_ok = Some(record(report, out, "TESTS_FAILED", "unit tests failed"));
            }
            let entry = ["main.py", "app.py", "cli.py"]
                .into_iter()
                .find(|f| dir.join(f).is_file());
            if let (true, Some(entry), true) =
                (options.smoke, entry, report.build_ok != Some(false))
            {
                let out = run_step(dir, "python3", &[entry, "--smoke"], options.timeout);
                report.smoke_ok = Some(record_smoke(report, out));
            }
        }
        ProjectKind::Node | ProjectKind::Generic => {}
    }
}

fn run_step(
    dir: &Path,
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> Result<CommandOutput, String> {
    process::run(program, args, dir, timeout).map_err(|e| e.to_string())
}

/// Record a pass/fail step; returns whether it passed.
fn record(report: &mut Report, out: Result<CommandOutput, String>, code: &str, what: &str) -> bool {
    match out {
        Ok(out) if out.success() => true,
        Ok(out) => {
            report.stderr_preview = process::preview(&out.stderr, 400);
            let reason = if out.timed_out { "timed out" } else { what };
            report.push(Severity::Error, code, reason, "");
            false
        }
        Err(message) => {
            report.push(Severity::Error, code, message, "");
            false
        }
    }
}

fn record_smoke(report: &mut Report, out: Result<CommandOutput, String>) -> bool {
    if let Ok(done) = &out {
        report.stdout_preview = process::preview(&done.stdout, 400);
    }
    match &out {
        Ok(done) if done.timed_out => {
            report.push(Severity::Error, "SMOKE_TIMEOUT", "smoke run timed out", "");
            false
        }
        _ => record(
            report,
            out,
            "SMOKE_FAILED",
            "smoke run exited with an error",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast() -> AuditOptions {
        AuditOptions {
            build: false,
            tests: false,
            smoke: false,
            timeout: Duration::from_secs(30),
        }
    }

    fn codes(report: &Report) -> Vec<&str> {
        report.issues.iter().map(|i| i.code.as_str()).collect()
    }

    #[test]
    fn missing_directory_fails() {
        let report = audit(Path::new("/definitely/not/here"), &fast());
        assert!(!report.passed);
        assert_eq!(codes(&report), vec!["NO_DIR"]);
    }

    #[test]
    fn bare_projects_get_essentials_warnings_but_pass() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        let report = audit(dir.path(), &fast());
        assert!(report.passed);
        for code in [
            "MISSING_README",
            "MISSING_LICENSE",
            "MISSING_GITIGNORE",
            "MISSING_CI",
            "MANIFEST_INCOMPLETE",
        ] {
            assert!(codes(&report).contains(&code), "{code} not reported");
        }
    }

    #[test]
    fn invalid_manifests_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Cargo.toml"), "[package\n").unwrap();
        let report = audit(dir.path(), &fast());
        assert!(!report.passed);
        assert!(codes(&report).contains(&"MANIFEST_INVALID"));
    }

    #[test]
    fn detects_hardcoded_paths() {
        assert!(has_windows_path(r#"let p = "C:\\Users\\me";"#));
        assert!(!has_windows_path("let p = \"colon: not a path\";"));
        assert!(has_posix_path("let p = \"/etc/hosts\";"));
        assert!(has_posix_path("let p = '/Users/me';"));
        assert!(!has_posix_path("let p = \"relative/etc/x\";"));
    }

    #[test]
    fn detects_secrets_but_not_ordinary_text() {
        let token = format!("ghp_{}", "a1".repeat(20));
        assert!(find_secret(&format!("let t = \"{token}\";")).is_some());
        assert!(find_secret(&["-----BEGIN RSA ", "PRIVATE KEY-----\nabc\n"].concat()).is_some());
        assert!(find_secret("let ghp_ = 1; // AKIA is a prefix").is_none());
    }

    #[test]
    fn secrets_in_sources_fail_the_audit() {
        let dir = tempfile::tempdir().unwrap();
        let token = format!("ghp_{}", "x9".repeat(20));
        fs::write(dir.path().join("leak.py"), format!("TOKEN = '{token}'\n")).unwrap();
        let report = audit(dir.path(), &fast());
        assert!(!report.passed);
        assert!(codes(&report).contains(&"SECRET_FOUND"));
    }

    #[test]
    fn complete_projects_have_no_issues() {
        let dir = tempfile::tempdir().unwrap();
        let options = crate::scaffold::ScaffoldOptions {
            name: "demo".into(),
            description: "d".into(),
            author: Some("A".into()),
            os_target: crate::model::OsTarget::All,
        };
        fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"demo\"\ndescription = \"d\"\nlicense = \"MIT\"\n",
        )
        .unwrap();
        crate::scaffold::ensure_essentials(dir.path(), &options).unwrap();
        let report = audit(dir.path(), &fast());
        assert!(report.passed);
        assert!(report.issues.is_empty(), "unexpected: {:?}", codes(&report));
    }
}
