//! Publishing a project as a GitHub repository with `git` and the `gh` CLI.
//!
//! Every command is built as an argument list and run without a shell, so names
//! and descriptions are never re-interpreted. Use [`PublishOptions::dry_run`] to
//! see the exact commands first.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;

use crate::error::{Error, Result};
use crate::process;

/// GitHub's limit for a repository description.
pub const MAX_DESCRIPTION_LEN: usize = 350;

const STEP_TIMEOUT: Duration = Duration::from_secs(180);

/// Who can see the new repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    /// Visible to everyone.
    Public,
    /// Visible to the owner and collaborators.
    Private,
}

/// The repository to create.
#[derive(Debug, Clone)]
pub struct RepoSpec {
    /// Repository name (without owner).
    pub name: String,
    /// Short description shown on GitHub.
    pub description: String,
    /// Visibility.
    pub visibility: Visibility,
    /// Organization or user to create it under; the signed-in user when `None`.
    pub owner: Option<String>,
}

/// How [`publish`] behaves.
#[derive(Debug, Clone)]
pub struct PublishOptions {
    /// Only report the commands, change nothing.
    pub dry_run: bool,
    /// Message of the first commit, used when there is something to commit.
    pub commit_message: String,
}

impl Default for PublishOptions {
    fn default() -> Self {
        Self {
            dry_run: false,
            commit_message: "Initial commit".to_owned(),
        }
    }
}

/// What [`publish`] did (or would do).
#[derive(Debug, Clone, Serialize)]
pub struct PublishReport {
    /// `owner/name` or just `name`.
    pub repository: String,
    /// Repository address when it was created.
    pub url: Option<String>,
    /// Commands in the order they run.
    pub commands: Vec<String>,
    /// `false` for a dry run.
    pub executed: bool,
}

/// Check that a description fits GitHub's limit and has no control characters.
pub fn validate_description(description: &str) -> Result<()> {
    let length = description.chars().count();
    if length == 0 || length > MAX_DESCRIPTION_LEN {
        return Err(Error::invalid(format!(
            "description is {length} characters; GitHub allows 1 to {MAX_DESCRIPTION_LEN}"
        )));
    }
    if description.chars().any(char::is_control) {
        return Err(Error::invalid(
            "description must not contain control characters",
        ));
    }
    Ok(())
}

/// Check a repository name against GitHub's rules.
pub fn validate_repo_name(name: &str) -> Result<()> {
    let valid = !name.is_empty()
        && name.len() <= 100
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && name != "."
        && name != "..";
    if valid {
        Ok(())
    } else {
        Err(Error::invalid(format!(
            "'{name}' is not a valid repository name"
        )))
    }
}

/// Create the repository for the project in `dir` and push it.
///
/// Initializes git when needed, commits pending changes, then runs
/// `gh repo create ... --source . --push`. Fails if `origin` already exists.
pub fn publish(dir: &Path, spec: &RepoSpec, options: &PublishOptions) -> Result<PublishReport> {
    if !dir.is_dir() {
        return Err(Error::invalid(format!(
            "project directory not found: {}",
            dir.display()
        )));
    }
    validate_repo_name(&spec.name)?;
    validate_description(&spec.description)?;

    let repository = match &spec.owner {
        Some(owner) => format!("{owner}/{}", spec.name),
        None => spec.name.clone(),
    };
    let visibility = match spec.visibility {
        Visibility::Public => "--public",
        Visibility::Private => "--private",
    };
    let create: Vec<&str> = vec![
        "repo",
        "create",
        &repository,
        visibility,
        "--description",
        &spec.description,
        "--source",
        ".",
        "--remote",
        "origin",
        "--push",
    ];
    let has_git = dir.join(".git").exists();

    let mut commands = Vec::new();
    if !has_git {
        commands.push("git init -b main".to_owned());
    }
    commands.push("git add -A".to_owned());
    commands.push(format!("git commit -m \"{}\"", options.commit_message));
    commands.push(display("gh", &create));

    if options.dry_run {
        return Ok(PublishReport {
            repository,
            url: None,
            commands,
            executed: false,
        });
    }

    for tool in ["git", "gh"] {
        if !process::is_available(tool) {
            return Err(Error::Command(format!(
                "'{tool}' is not installed or not on PATH"
            )));
        }
    }
    step(
        dir,
        "gh",
        &["auth", "status"],
        "gh is not signed in; run `gh auth login`",
    )?;
    if has_git
        && process::run("git", &["remote", "get-url", "origin"], dir, STEP_TIMEOUT)?.success()
    {
        return Err(Error::invalid(
            "a remote named 'origin' already exists; nothing was changed",
        ));
    }
    if !has_git {
        step(dir, "git", &["init", "-b", "main"], "git init failed")?;
    }
    step(dir, "git", &["add", "-A"], "git add failed")?;
    let pending = process::run("git", &["status", "--porcelain"], dir, STEP_TIMEOUT)?;
    if !pending.stdout.trim().is_empty() {
        step(
            dir,
            "git",
            &["commit", "-m", &options.commit_message],
            "git commit failed",
        )?;
    }
    if !process::run("git", &["rev-parse", "--verify", "HEAD"], dir, STEP_TIMEOUT)?.success() {
        return Err(Error::invalid(
            "there is nothing to commit; add files first",
        ));
    }
    let created = step(dir, "gh", &create, "gh repo create failed")?;
    let url = created
        .stdout
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| line.starts_with("https://"))
        .map(str::to_owned);
    Ok(PublishReport {
        repository,
        url,
        commands,
        executed: true,
    })
}

fn step(dir: &Path, program: &str, args: &[&str], failure: &str) -> Result<process::CommandOutput> {
    let out = process::run(program, args, dir, STEP_TIMEOUT)?;
    if out.success() {
        Ok(out)
    } else {
        let detail = process::preview(&format!("{}\n{}", out.stderr, out.stdout), 400);
        Err(Error::Command(format!("{failure}: {detail}")))
    }
}

fn display(program: &str, args: &[&str]) -> String {
    let quoted: Vec<String> = args
        .iter()
        .map(|arg| {
            if arg.chars().any(|c| c.is_whitespace() || c == '"') {
                format!("\"{}\"", arg.replace('"', "\\\""))
            } else {
                (*arg).to_owned()
            }
        })
        .collect();
    format!("{program} {}", quoted.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(description: &str) -> RepoSpec {
        RepoSpec {
            name: "amber-orbit".into(),
            description: description.into(),
            visibility: Visibility::Public,
            owner: None,
        }
    }

    #[test]
    fn description_limits_are_enforced() {
        assert!(validate_description("ok").is_ok());
        assert!(validate_description(&"x".repeat(350)).is_ok());
        assert!(validate_description(&"x".repeat(351)).is_err());
        assert!(validate_description("").is_err());
        assert!(validate_description("line\nbreak").is_err());
    }

    #[test]
    fn repository_names_are_checked() {
        for good in ["amber-orbit", "a.b_c", "X1"] {
            assert!(validate_repo_name(good).is_ok());
        }
        for bad in ["", "..", "has space", "slash/name", "semi;colon"] {
            assert!(validate_repo_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn dry_run_lists_commands_and_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let options = PublishOptions {
            dry_run: true,
            ..PublishOptions::default()
        };
        let report = publish(dir.path(), &spec("A fine project."), &options).unwrap();
        assert!(!report.executed);
        assert_eq!(report.commands[0], "git init -b main");
        assert!(report.commands.last().unwrap().contains("--public"));
        assert!(report
            .commands
            .last()
            .unwrap()
            .contains("\"A fine project.\""));
        assert!(!dir.path().join(".git").exists());
    }

    #[test]
    fn owner_is_part_of_the_repository() {
        let dir = tempfile::tempdir().unwrap();
        let mut repo = spec("d");
        repo.owner = Some("acme".into());
        repo.visibility = Visibility::Private;
        let options = PublishOptions {
            dry_run: true,
            ..PublishOptions::default()
        };
        let report = publish(dir.path(), &repo, &options).unwrap();
        assert_eq!(report.repository, "acme/amber-orbit");
        assert!(report.commands.last().unwrap().contains("--private"));
    }

    #[test]
    fn invalid_input_is_rejected_before_anything_runs() {
        let dir = tempfile::tempdir().unwrap();
        let options = PublishOptions::default();
        assert!(publish(dir.path(), &spec(""), &options).is_err());
        assert!(publish(Path::new("/definitely/not/here"), &spec("d"), &options).is_err());
    }
}
