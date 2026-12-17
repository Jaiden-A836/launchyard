//! Builds, tests and smoke-runs real generated projects, one per genre.
//!
//! These tests invoke `cargo`, so they take a few seconds each.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::Duration;

use launchyard::diagnostics::{self, AuditOptions};
use launchyard::process;
use launchyard::{Factory, GenerateOptions, GeneratedProject, Pack, Registry};

fn generate(
    genre: &str,
    count: usize,
    seed: u64,
    desktop_shell: bool,
) -> (tempfile::TempDir, Vec<GeneratedProject>) {
    let out = tempfile::tempdir().expect("tempdir");
    let pack = Pack::builtin().expect("built-in pack");
    let mut registry = Registry::in_memory();
    let mut options = GenerateOptions::new(genre, out.path());
    options.count = count;
    options.seed = seed;
    options.edition = Some("rust-web".into());
    options.author = Some("Test Author".into());
    options.desktop_shell = desktop_shell;
    let projects = Factory::new(&pack, &mut registry)
        .generate(&options)
        .expect("generates");
    (out, projects)
}

fn full_audit(project: &GeneratedProject) {
    let options = AuditOptions {
        build: true,
        tests: true,
        smoke: true,
        timeout: Duration::from_secs(900),
    };
    let report = diagnostics::audit(&project.path, &options);
    assert!(
        report.passed,
        "{} failed: {:#?}",
        project.spec.slug, report.issues
    );
    assert!(
        report.issues.is_empty(),
        "{} has findings: {:#?}",
        project.spec.slug,
        report.issues
    );
    assert_eq!(report.smoke_ok, Some(true));
    assert!(
        report.stdout_preview.contains(&project.spec.slug),
        "smoke output: {}",
        report.stdout_preview
    );
}

fn clippy_and_fmt(project: &GeneratedProject) {
    let timeout = Duration::from_secs(900);
    let fmt =
        process::run("cargo", &["fmt", "--check"], &project.path, timeout).expect("cargo fmt");
    assert!(
        fmt.success(),
        "{} is not rustfmt-clean:\n{}",
        project.spec.slug,
        fmt.stdout
    );
    let clippy = process::run(
        "cargo",
        &["clippy", "--all-targets", "--quiet", "--", "-D", "warnings"],
        &project.path,
        timeout,
    )
    .expect("cargo clippy");
    assert!(
        clippy.success(),
        "{} has clippy findings:\n{}",
        project.spec.slug,
        clippy.stderr
    );
}

/// Start the built program without opening a browser and fetch its page like a browser would.
fn window_serves_its_page(project: &GeneratedProject) {
    let exe = project.path.join("target/debug").join(&project.spec.slug);
    let mut child = Command::new(exe)
        .args(["--no-open", "--port", "0"])
        .current_dir(&project.path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the window starts");
    let mut lines = BufReader::new(child.stdout.take().expect("stdout"));
    let fetched = (|| {
        let mut address = String::new();
        for _ in 0..8 {
            let mut line = String::new();
            if lines.read_line(&mut line).ok()? == 0 {
                return None;
            }
            if line.starts_with("http://127.0.0.1:") {
                address = line.trim().to_owned();
                break;
            }
        }
        let target = address.strip_prefix("http://")?;
        let (host, path) = target.split_once('/')?;
        let mut stream = TcpStream::connect(host).ok()?;
        write!(stream, "GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").ok()?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer).ok()?;
        Some(answer)
    })();
    child.kill().ok();
    child.wait().ok();
    let answer =
        fetched.unwrap_or_else(|| panic!("{} printed no usable address", project.spec.slug));
    assert!(
        answer.starts_with("HTTP/1.1 200"),
        "{}: {answer}",
        project.spec.slug
    );
    assert!(
        answer.contains("<title>"),
        "{} served no page",
        project.spec.slug
    );
}

#[test]
fn arcade_projects_build_pass_their_tests_and_run() {
    let (_out, projects) = generate("arcade", 2, 11, false);
    for project in &projects {
        full_audit(project);
        clippy_and_fmt(project);
        window_serves_its_page(project);
    }
}

#[test]
fn workflow_projects_build_pass_their_tests_and_run() {
    let (_out, projects) = generate("workflow", 2, 12, false);
    for project in &projects {
        full_audit(project);
        clippy_and_fmt(project);
        window_serves_its_page(project);
    }
}

#[test]
fn utility_projects_build_pass_their_tests_and_run() {
    let (_out, projects) = generate("utility", 2, 13, false);
    for project in &projects {
        full_audit(project);
        clippy_and_fmt(project);
        window_serves_its_page(project);
    }
}

#[test]
fn desktop_shell_compiles_and_passes_its_own_tests() {
    let (_out, projects) = generate("utility", 1, 14, true);
    let project = &projects[0];
    assert!(project.path.join("examples/desktop_shell.rs").is_file());
    let timeout = Duration::from_secs(900);
    let tests = process::run(
        "cargo",
        &["test", "--example", "desktop_shell", "--quiet"],
        &project.path,
        timeout,
    )
    .expect("cargo test");
    assert!(tests.success(), "{}", tests.stderr);
    let clippy = process::run(
        "cargo",
        &["clippy", "--examples", "--quiet", "--", "-D", "warnings"],
        &project.path,
        timeout,
    )
    .expect("cargo clippy");
    assert!(clippy.success(), "{}", clippy.stderr);
}
