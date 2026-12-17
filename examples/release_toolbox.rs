//! Use the release tools on any existing project folder, without the factory.
//!
//! Run with `cargo run --example release_toolbox -- <project-folder>`. It adds
//! whatever release files are missing, then lists what the project check finds.

use std::path::PathBuf;

use launchyard::diagnostics::{self, AuditOptions};
use launchyard::scaffold::{self, ScaffoldOptions};

fn main() -> launchyard::Result<()> {
    let dir: PathBuf = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or_else(|| launchyard::Error::invalid("usage: release_toolbox <project-folder>"))?;

    let report = scaffold::ensure_essentials(&dir, &ScaffoldOptions::for_dir(&dir))?;
    println!("created: {:?}", report.created);

    let options = AuditOptions {
        build: false,
        smoke: false,
        ..AuditOptions::default()
    };
    let audit = diagnostics::audit(&dir, &options);
    for issue in &audit.issues {
        println!("{:?} {}: {}", issue.severity, issue.code, issue.message);
    }
    println!("passed: {}", audit.passed);
    Ok(())
}
