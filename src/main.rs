//! Binary entry point; all behavior lives in [`launchyard::cli`].

use std::process::ExitCode;

fn main() -> ExitCode {
    launchyard::cli::run(std::env::args_os())
}
