//! Command line front end of @@title@@.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use @@snake@@::{render, run, smoke, Options, MODE, TASK};

const ACCENT: &str = "\x1b[38;2;@@slot.theme.accent_rgb@@m";
const RESET: &str = "\x1b[0m";

enum Command {
    Run { path: PathBuf, options: Options },
    Smoke,
    Help,
    Version,
}

fn help() -> String {
    format!(
        "@@title@@ - {TASK}

USAGE:
    @@slug@@ [OPTIONS] [PATH]

OPTIONS:
    --apply          Carry out the changes (without it, nothing is modified)
    --prefix <TEXT>  Text put in front of renamed files
    --smoke          Run a self check in a temporary folder
    --help           Show this help
    --version        Show the version

PATH is the folder to look at and defaults to the current folder.
Mode: {MODE}."
    )
}

fn parse_args<I: Iterator<Item = String>>(mut args: I) -> Result<Command, String> {
    let mut path = PathBuf::from(".");
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--version" | "-V" => return Ok(Command::Version),
            "--smoke" => return Ok(Command::Smoke),
            "--apply" => options.apply = true,
            "--prefix" => options.prefix = args.next().ok_or("--prefix needs a value")?,
            flag if flag.starts_with('-') => return Err(format!("unknown option '{flag}'")),
            folder => path = PathBuf::from(folder),
        }
    }
    Ok(Command::Run { path, options })
}

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            println!("{}", help());
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!("@@slug@@ {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::Smoke) => {
            let dir = std::env::temp_dir().join(format!("@@slug@@-smoke-{}", std::process::id()));
            let outcome = smoke(&dir);
            fs::remove_dir_all(&dir).ok();
            match outcome {
                Ok(detail) => {
                    println!("{{\"project\":\"@@slug@@\",\"status\":\"ok\",\"detail\":\"{detail}\"}}");
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("error: self check failed: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        Ok(Command::Run { path, options }) => match run(&path, &options) {
            Ok(report) => {
                eprintln!("{ACCENT}@@title@@{RESET}: {TASK}");
                print!("{}", render(&report));
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("error: {}: {err}", path.display());
                ExitCode::FAILURE
            }
        },
        Err(message) => {
            eprintln!("error: {message}\n\n{}", help());
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, String> {
        parse_args(args.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn parses_path_and_flags() {
        match parse(&["--apply", "--prefix", "x", "photos"]) {
            Ok(Command::Run { path, options }) => {
                assert_eq!(path, PathBuf::from("photos"));
                assert!(options.apply);
                assert_eq!(options.prefix, "x");
            }
            _ => panic!("expected a run command"),
        }
    }

    #[test]
    fn defaults_to_the_current_folder_without_applying() {
        match parse(&[]) {
            Ok(Command::Run { path, options }) => {
                assert_eq!(path, PathBuf::from("."));
                assert!(!options.apply);
            }
            _ => panic!("expected a run command"),
        }
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&["--prefix"]).is_err());
        assert!(parse(&["--bogus"]).is_err());
    }
}
