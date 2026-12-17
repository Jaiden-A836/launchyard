//! Command line interface: every command works for people (readable text) and for
//! automation (`--json` prints one stable JSON document with `ok`, `exit_code`,
//! `summary` and `data`).

use std::ffi::OsString;
use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode as ProcessExit;

use clap::{Args, Parser, Subcommand};
use serde_json::{json, Value};

use crate::bridge;
use crate::diagnostics::{self, AuditOptions, Severity};
use crate::docs;
use crate::error::{Error, Result};
use crate::factory::{read_manifest, Factory, GenerateOptions, GeneratedProject};
use crate::model::{CommandResult, ExitCode, OsTarget};
use crate::names;
use crate::pack::Pack;
use crate::process;
use crate::publish::{self, PublishOptions, RepoSpec, Visibility};
use crate::queue::{self, Pacing};
use crate::registry::Registry;
use crate::scaffold::{self, ScaffoldOptions};
use crate::verify;

#[derive(Parser)]
#[command(
    name = "launchyard",
    version,
    about = "Mass-produce small, distinct, commercial-ready Rust projects and ship them to GitHub",
    propagate_version = true
)]
struct Cli {
    /// Print one JSON document instead of text (for scripts and agents)
    #[arg(long, global = true)]
    json: bool,

    /// Do not ask for confirmation
    #[arg(short = 'y', long, global = true, alias = "non-interactive")]
    yes: bool,

    /// Use a component pack from this folder instead of the built-in one
    #[arg(long, global = true, env = "LAUNCHYARD_PACK", value_name = "DIR")]
    pack: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List genres, components and tunables of the pack
    List {
        /// Show only this genre
        #[arg(long)]
        genre: Option<String>,
    },
    /// Generate a batch of unique projects
    Generate(GenerateArgs),
    /// Add a local desktop shell (examples/desktop_shell.rs) to a Rust project
    Convert {
        /// Project folder
        project_dir: PathBuf,
        /// Binary to run; defaults to the one in Cargo.toml
        #[arg(long)]
        bin: Option<String>,
    },
    /// Build a documentation page (docs/index.html) from a project's README
    Docs {
        /// Project folder
        project_dir: PathBuf,
        /// Replace an existing page
        #[arg(long)]
        force: bool,
    },
    /// Make throwaway test projects (test1, test2, ...) to check the tool itself; never touches GitHub
    Dev(DevArgs),
    /// Check a project: essentials, secrets, build, tests and smoke run
    Check(CheckArgs),
    /// Create any missing README, LICENSE, .gitignore, changelog, CI and launchers
    Scaffold(ScaffoldArgs),
    /// Create a GitHub repository for a project and push it (needs git and gh)
    Ship(ShipArgs),
    /// Publish every unpublished project in a folder, paced to stay under GitHub's limits
    ShipAll {
        /// Folder containing generated projects
        dir: PathBuf,
        #[command(flatten)]
        repo: RepoArgs,
    },
    /// Check that a folder of generated projects has unique names and code
    Verify {
        /// Folder containing generated projects
        dir: PathBuf,
        /// Registry to compare with; defaults to the folder's own registry if present
        #[arg(long, env = "LAUNCHYARD_REGISTRY")]
        registry: Option<PathBuf>,
    },
    /// Inspect or extend the registry of used names
    Registry {
        #[command(subcommand)]
        action: RegistryAction,
        /// Registry file
        #[arg(long, env = "LAUNCHYARD_REGISTRY", global = true)]
        registry: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum RegistryAction {
    /// List every registered project and reserved name
    List,
    /// Reserve names so the factory never uses them
    Reserve {
        /// Names to reserve
        #[arg(required = true)]
        names: Vec<String>,
    },
}

#[derive(Args)]
struct DevArgs {
    /// Genre to build; repeat for several. Default: every genre
    #[arg(long = "genre")]
    genres: Vec<String>,
    /// Projects per genre
    #[arg(long, default_value_t = 1)]
    count: usize,
    /// Seed for all random choices
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Systems the projects support: windows, macos, linux, all, or mixed
    #[arg(long = "os", default_value = "all")]
    os_target: OsTarget,
    /// Edition to build (see `list`), or mixed for a random one per project
    #[arg(long, default_value = "mixed")]
    edition: String,
    /// Folder for the throwaway projects
    #[arg(long, default_value = "./launchyard-dev")]
    out: PathBuf,
    /// Keep the projects afterwards so you can try them
    #[arg(long)]
    keep: bool,
    /// Only generate; do not build, test or run them
    #[arg(long)]
    no_audit: bool,
    /// Delete the throwaway projects found in --out and stop
    #[arg(long)]
    clean: bool,
}

#[derive(Args)]
struct GenerateArgs {
    /// Genre to produce (see `list`)
    #[arg(long, default_value = "arcade")]
    genre: String,
    /// Number of projects
    #[arg(long, default_value_t = 3)]
    count: usize,
    /// Seed for all random choices
    #[arg(long, default_value_t = 42)]
    seed: u64,
    /// Systems the projects support: windows, macos, linux, all, or mixed (a random choice per project)
    #[arg(long = "os", default_value = "mixed")]
    os_target: OsTarget,
    /// Edition to build (see `list`), or mixed for a random one per project
    #[arg(long, default_value = "mixed")]
    edition: String,
    /// Output folder
    #[arg(long, default_value = "./launchyard-output")]
    out: PathBuf,
    /// Copyright holder for LICENSE
    #[arg(long)]
    author: Option<String>,
    /// Registry file; defaults to <out>/.launchyard/registry.json
    #[arg(long, env = "LAUNCHYARD_REGISTRY")]
    registry: Option<PathBuf>,
    /// Also add a local desktop shell to every project
    #[arg(long)]
    desktop_shell: bool,
    /// Build and smoke-run every project after generating it
    #[arg(long)]
    verify: bool,
    /// Publish every project as a GitHub repository (needs --yes)
    #[arg(long)]
    ship: bool,
    #[command(flatten)]
    repo: RepoArgs,
}

#[derive(Args)]
struct RepoArgs {
    /// Create private repositories instead of public ones
    #[arg(long)]
    private: bool,
    /// Create repositories under this user or organization
    #[arg(long)]
    owner: Option<String>,
}

#[derive(Args)]
struct CheckArgs {
    /// Project folder
    project_dir: PathBuf,
    /// Also run the project's tests
    #[arg(long)]
    tests: bool,
    /// Skip the build
    #[arg(long)]
    no_build: bool,
    /// Skip the --smoke run
    #[arg(long)]
    no_smoke: bool,
}

#[derive(Args)]
struct ScaffoldArgs {
    /// Project folder
    project_dir: PathBuf,
    /// Launch scripts to create: windows, macos, linux or all
    #[arg(long = "os", default_value = "all")]
    os_target: OsTarget,
    /// Project name for README and LICENSE; defaults to the folder name
    #[arg(long)]
    name: Option<String>,
    /// One paragraph for the README
    #[arg(long)]
    description: Option<String>,
    /// Copyright holder for LICENSE
    #[arg(long)]
    author: Option<String>,
}

#[derive(Args)]
struct ShipArgs {
    /// Project folder
    project_dir: PathBuf,
    /// Repository name; defaults to the project name
    #[arg(long)]
    name: Option<String>,
    /// Repository description (at most 350 characters); defaults to the generated one
    #[arg(long)]
    description: Option<String>,
    /// Copyright holder for a LICENSE created on the way
    #[arg(long)]
    author: Option<String>,
    /// Show the commands without running them
    #[arg(long)]
    dry_run: bool,
    #[command(flatten)]
    repo: RepoArgs,
}

/// What a command produced: the JSON result plus readable lines.
struct Outcome {
    result: CommandResult,
    lines: Vec<String>,
}

impl Outcome {
    fn ok(command: &str, summary: impl Into<String>, data: Value, lines: Vec<String>) -> Self {
        Self {
            result: CommandResult::new(command, true, ExitCode::Ok, summary, data),
            lines,
        }
    }
}

/// Run the command line tool with `args` (the first item is the program name).
pub fn run<I, T>(args: I) -> ProcessExit
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(err) => {
            err.print().ok();
            return ProcessExit::from(if err.use_stderr() { 2 } else { 0 });
        }
    };
    let name = command_name(&cli.command);
    let (result, lines) = match dispatch(&cli) {
        Ok(outcome) => (outcome.result, outcome.lines),
        Err(error) => (
            CommandResult::new(
                name,
                false,
                error.exit_code(),
                error.to_string(),
                Value::Null,
            ),
            Vec::new(),
        ),
    };
    emit(&result, &lines, cli.json);
    ProcessExit::from(u8::try_from(result.exit_code).unwrap_or(1))
}

fn command_name(command: &Command) -> &'static str {
    match command {
        Command::List { .. } => "list",
        Command::Generate(_) => "generate",
        Command::Convert { .. } => "convert",
        Command::Docs { .. } => "docs",
        Command::Dev(_) => "dev",
        Command::Check(_) => "check",
        Command::Scaffold(_) => "scaffold",
        Command::Ship(_) => "ship",
        Command::ShipAll { .. } => "ship-all",
        Command::Verify { .. } => "verify",
        Command::Registry { .. } => "registry",
    }
}

fn emit(result: &CommandResult, lines: &[String], as_json: bool) {
    if as_json {
        match serde_json::to_string_pretty(result) {
            Ok(text) => println!("{text}"),
            Err(err) => eprintln!("cannot encode result: {err}"),
        }
        return;
    }
    let status = if result.ok { "OK" } else { "FAIL" };
    let line = format!("[{status}] {}: {}", result.command, result.summary);
    if result.ok {
        println!("{line}");
    } else {
        eprintln!("{line}");
    }
    for detail in lines {
        println!("  {detail}");
    }
}

fn load_pack(cli: &Cli) -> Result<Pack> {
    match &cli.pack {
        Some(dir) => Pack::from_dir(dir),
        None => Pack::builtin(),
    }
}

fn dispatch(cli: &Cli) -> Result<Outcome> {
    match &cli.command {
        Command::List { genre } => list(&load_pack(cli)?, genre.as_deref()),
        Command::Generate(args) => generate(cli, args),
        Command::Convert { project_dir, bin } => {
            let report = bridge::add_desktop_shell(project_dir, bin.as_deref())?;
            let line = format!(
                "run it with: cargo run --example desktop_shell ({})",
                report.shell.display()
            );
            Ok(Outcome::ok(
                "convert",
                "Desktop shell created.",
                json!(report),
                vec![line],
            ))
        }
        Command::Docs { project_dir, force } => docs_command(project_dir, *force),
        Command::Dev(args) => dev(cli, args),
        Command::Check(args) => check(args),
        Command::Scaffold(args) => scaffold_command(args),
        Command::Ship(args) => ship(cli, args),
        Command::ShipAll { dir, repo } => ship_all(cli, dir, repo),
        Command::Verify { dir, registry } => verify_command(dir, registry.as_deref()),
        Command::Registry { action, registry } => registry_command(action, registry.as_deref()),
    }
}

fn list(pack: &Pack, only: Option<&str>) -> Result<Outcome> {
    let mut lines = Vec::new();
    let mut shown = serde_json::Map::new();
    for (key, genre) in &pack.genres {
        if only.is_some_and(|wanted| wanted != key) {
            continue;
        }
        lines.push(format!("{key}: {}", genre.label));
        for (id, edition) in &genre.editions {
            lines.push(format!("  edition {id}: {}", edition.label));
        }
        for (slot, options) in &genre.slots {
            let ids: Vec<&str> = options.iter().map(|o| o.id.as_str()).collect();
            lines.push(format!("  {slot}: {}", ids.join(", ")));
        }
        shown.insert(key.clone(), json!(genre));
    }
    if shown.is_empty() {
        let known: Vec<&str> = pack.genres.keys().map(String::as_str).collect();
        return Err(Error::invalid(format!(
            "unknown genre (available: {})",
            known.join(", ")
        )));
    }
    let summary = format!(
        "Pack '{}' {}: {} genre(s).",
        pack.name,
        pack.version,
        shown.len()
    );
    Ok(Outcome::ok("list", summary, Value::Object(shown), lines))
}

fn confirm(question: &str, cli: &Cli, required: bool) -> Result<()> {
    if cli.yes {
        return Ok(());
    }
    let interactive = !cli.json && io::stdin().is_terminal();
    if !interactive {
        return if required {
            Err(Error::invalid(
                "this changes things outside the output folder; pass --yes to confirm",
            ))
        } else {
            Ok(())
        };
    }
    print!("{question} [y/N]: ");
    io::stdout().flush().ok();
    let mut answer = String::new();
    io::stdin()
        .lock()
        .read_line(&mut answer)
        .map_err(|e| Error::io("stdin", e))?;
    if matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
        Ok(())
    } else {
        Err(Error::invalid("cancelled"))
    }
}

fn generate(cli: &Cli, args: &GenerateArgs) -> Result<Outcome> {
    let pack = load_pack(cli)?;
    pack.genre_keys(&args.genre)?;
    let question = format!(
        "Generate {} '{}' project(s) into {}?",
        args.count,
        args.genre,
        args.out.display()
    );
    confirm(&question, cli, false)?;
    if args.ship {
        confirm(
            "Publish every generated project as a GitHub repository?",
            cli,
            true,
        )?;
    }

    let registry_path = args
        .registry
        .clone()
        .unwrap_or_else(|| Registry::default_path(&args.out));
    let mut registry = Registry::open(&registry_path)?;
    let mut options = GenerateOptions::new(&args.genre, &args.out);
    options.count = args.count;
    options.seed = args.seed;
    options.os_target = args.os_target;
    options.edition = edition_choice(&args.edition);
    options.author = args.author.clone();
    options.desktop_shell = args.desktop_shell;
    let projects = Factory::new(&pack, &mut registry).generate(&options)?;

    let mut entries = Vec::new();
    let mut lines = Vec::new();
    let mut failed = 0;
    for project in &projects {
        let mut entry = json!(project);
        let mut notes = Vec::new();
        if args.verify {
            let report = diagnostics::audit(&project.path, &AuditOptions::default());
            failed += usize::from(!report.passed);
            notes.push(
                if report.passed {
                    "verified"
                } else {
                    "verification FAILED"
                }
                .to_owned(),
            );
            entry["verification"] = json!(report);
        }
        let suffix = if notes.is_empty() {
            String::new()
        } else {
            format!("  ({})", notes.join(", "))
        };
        lines.push(format!("{}{suffix}", project.path.display()));
        entries.push(entry);
    }
    if args.ship {
        let finished = queue::run(
            projects.iter().enumerate().collect::<Vec<_>>(),
            &Pacing::default(),
            |(_, project)| publish_project(project, &args.repo),
            |(_, project)| project.spec.slug.clone(),
        );
        for ((index, project), result) in finished {
            match result {
                Ok(report) => {
                    let url = report
                        .url
                        .clone()
                        .unwrap_or_else(|| report.repository.clone());
                    lines.push(format!("{}: {url}", project.spec.slug));
                    entries[index]["repository"] = json!(report);
                }
                Err(err) => {
                    failed += 1;
                    lines.push(format!("{}: publish FAILED: {err}", project.spec.slug));
                    entries[index]["repository_error"] = json!(err.to_string());
                }
            }
        }
    }
    let data = json!({ "projects": entries, "registry": registry_path });
    let summary = format!(
        "Generated {} distinct '{}' project(s).",
        projects.len(),
        args.genre
    );
    if failed > 0 {
        let mut outcome = Outcome::ok(
            "generate",
            format!("{summary} {failed} step(s) failed."),
            data,
            lines,
        );
        outcome.result.ok = false;
        outcome.result.exit_code = ExitCode::CheckFailed.into();
        return Ok(outcome);
    }
    Ok(Outcome::ok("generate", summary, data, lines))
}

/// `mixed` means no fixed edition.
fn edition_choice(text: &str) -> Option<String> {
    (!text.eq_ignore_ascii_case("mixed")).then(|| text.to_ascii_lowercase())
}

fn docs_command(dir: &Path, force: bool) -> Result<Outcome> {
    let report = docs::write_site(dir, force)?;
    let summary = if report.written {
        format!("Wrote {}.", docs::SITE_FILE)
    } else {
        format!(
            "{} already exists; pass --force to replace it.",
            docs::SITE_FILE
        )
    };
    let lines = vec![report.page.display().to_string()];
    Ok(Outcome::ok("docs", summary, json!(report), lines))
}

/// Whether `dir` is a project that launchyard marked as throwaway.
fn is_throwaway(dir: &Path) -> bool {
    read_manifest(dir).is_ok_and(|manifest| manifest.throwaway)
}

fn dev_clean(out: &Path) -> Result<Outcome> {
    let mut removed = Vec::new();
    if out.is_dir() {
        let entries = fs::read_dir(out).map_err(|e| Error::io(out, e))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && is_throwaway(&path) && fs::remove_dir_all(&path).is_ok() {
                removed.push(path.display().to_string());
            }
        }
        fs::remove_dir(out).ok();
    }
    let summary = format!("Removed {} throwaway project(s).", removed.len());
    Ok(Outcome::ok(
        "dev",
        summary,
        json!({ "removed": removed }),
        removed.clone(),
    ))
}

fn dev(cli: &Cli, args: &DevArgs) -> Result<Outcome> {
    if args.clean {
        return dev_clean(&args.out);
    }
    let pack = load_pack(cli)?;
    let genres: Vec<String> = if args.genres.is_empty() {
        pack.families()
    } else {
        for genre in &args.genres {
            pack.genre_keys(genre)?;
        }
        args.genres.clone()
    };
    // Throwaway projects use a registry that is never saved, so they leave no trace.
    let mut registry = Registry::in_memory();
    let (mut entries, mut lines, mut failed) = (Vec::new(), Vec::new(), 0usize);
    let mut made = Vec::new();
    for genre in &genres {
        let mut options = GenerateOptions::new(genre, &args.out);
        options.count = args.count;
        options.seed = args.seed;
        options.throwaway = true;
        options.os_target = args.os_target;
        options.edition = edition_choice(&args.edition);
        made.extend(Factory::new(&pack, &mut registry).generate(&options)?);
    }
    for project in &made {
        let name = &project.spec.slug;
        let verdict = if args.no_audit {
            entries
                .push(json!({ "name": name, "genre": project.spec.genre, "path": project.path }));
            "generated".to_owned()
        } else {
            // Debug builds only: the point is to see quickly whether the tool works.
            let report = diagnostics::audit(
                &project.path,
                &AuditOptions {
                    tests: true,
                    ..AuditOptions::default()
                },
            );
            failed += usize::from(!report.passed);
            entries.push(json!({ "name": name, "genre": project.spec.genre, "passed": report.passed, "issues": report.issues }));
            if report.passed { "passed" } else { "FAILED" }.to_owned()
        };
        let place = if args.keep {
            format!("  {}", project.path.display())
        } else {
            String::new()
        };
        lines.push(format!("{name} ({}): {verdict}{place}", project.spec.genre));
    }
    if !args.keep {
        for project in &made {
            if is_throwaway(&project.path) {
                fs::remove_dir_all(&project.path).ok();
            }
        }
        fs::remove_dir(&args.out).ok();
    }
    let kept = if args.keep {
        " Kept for you to try."
    } else {
        " Removed afterwards."
    };
    let summary = format!(
        "Built {} throwaway project(s), {failed} failed.{kept}",
        made.len()
    );
    let mut outcome = Outcome::ok("dev", summary, json!({ "projects": entries }), lines);
    if failed > 0 {
        outcome.result.ok = false;
        outcome.result.exit_code = ExitCode::CheckFailed.into();
    }
    Ok(outcome)
}

fn publish_project(project: &GeneratedProject, repo: &RepoArgs) -> Result<publish::PublishReport> {
    let spec = RepoSpec {
        name: project.spec.slug.clone(),
        description: project.spec.description.clone(),
        visibility: visibility(repo),
        owner: repo.owner.clone(),
    };
    publish::publish(&project.path, &spec, &PublishOptions::default())
}

fn visibility(repo: &RepoArgs) -> Visibility {
    if repo.private {
        Visibility::Private
    } else {
        Visibility::Public
    }
}

fn check(args: &CheckArgs) -> Result<Outcome> {
    let options = AuditOptions {
        build: !args.no_build,
        tests: args.tests,
        smoke: !args.no_smoke,
        ..AuditOptions::default()
    };
    let report = diagnostics::audit(&args.project_dir, &options);
    let lines: Vec<String> = report
        .issues
        .iter()
        .map(|issue| {
            let level = if issue.severity == Severity::Error {
                "error"
            } else {
                "warning"
            };
            let place = if issue.file.is_empty() {
                String::new()
            } else {
                format!(" ({})", issue.file)
            };
            format!("{level} {}: {}{place}", issue.code, issue.message)
        })
        .collect();
    let (ok, code, summary) = if report.passed {
        (true, ExitCode::Ok, "All checks passed.")
    } else {
        (false, ExitCode::CheckFailed, "Problems found.")
    };
    Ok(Outcome {
        result: CommandResult::new("check", ok, code, summary, json!(report)),
        lines,
    })
}

fn scaffold_command(args: &ScaffoldArgs) -> Result<Outcome> {
    let mut options = ScaffoldOptions::for_dir(&args.project_dir);
    if let Some(name) = &args.name {
        options.name.clone_from(name);
    }
    options.description = args.description.clone().unwrap_or_default();
    options.author.clone_from(&args.author);
    options.os_target = args.os_target;
    let report = scaffold::ensure_essentials(&args.project_dir, &options)?;
    let mut lines: Vec<String> = report
        .created
        .iter()
        .map(|f| format!("created {f}"))
        .collect();
    lines.extend(
        report
            .already_present
            .iter()
            .map(|f| format!("kept    {f}")),
    );
    let summary = format!(
        "Created {} file(s), kept {}.",
        report.created.len(),
        report.already_present.len()
    );
    Ok(Outcome::ok("scaffold", summary, json!(report), lines))
}

/// Publish every project in `dir` that has no `origin` remote yet, paced by the queue.
fn ship_all(cli: &Cli, dir: &Path, repo: &RepoArgs) -> Result<Outcome> {
    let mut pending: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|err| Error::io(dir, err))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.join("launchyard.json").is_file())
        .filter(|path| read_manifest(path).is_ok_and(|m| !m.throwaway))
        .filter(|path| {
            let timeout = std::time::Duration::from_secs(30);
            !process::run("git", &["remote", "get-url", "origin"], path, timeout)
                .is_ok_and(|out| out.success())
        })
        .collect();
    pending.sort();
    confirm(
        &format!(
            "Publish {} project(s) from {} to GitHub?",
            pending.len(),
            dir.display()
        ),
        cli,
        true,
    )?;
    let total = pending.len();
    let finished = queue::run(
        pending,
        &Pacing::default(),
        |path| {
            let args = ShipArgs {
                project_dir: path.clone(),
                name: None,
                description: None,
                author: None,
                dry_run: false,
                repo: RepoArgs {
                    private: repo.private,
                    owner: repo.owner.clone(),
                },
            };
            ship_inner(None, &args).map(|outcome| outcome.result.summary)
        },
        |path| path.display().to_string(),
    );
    let mut lines = Vec::new();
    let mut failed = 0;
    for (path, result) in &finished {
        match result {
            Ok(summary) => lines.push(format!("{}: {summary}", path.display())),
            Err(err) => {
                failed += 1;
                lines.push(format!("{}: FAILED: {err}", path.display()));
            }
        }
    }
    let summary = format!("Published {} of {total} project(s).", total - failed);
    let data = json!({ "published": total - failed, "failed": failed });
    let mut outcome = Outcome::ok("ship-all", summary, data, lines);
    if failed > 0 {
        outcome.result.ok = false;
        outcome.result.exit_code = ExitCode::CheckFailed.into();
    }
    Ok(outcome)
}

fn ship(cli: &Cli, args: &ShipArgs) -> Result<Outcome> {
    ship_inner(Some(cli), args)
}

/// `ask` is the CLI to confirm with; `None` skips the question (the caller asked already).
fn ship_inner(ask: Option<&Cli>, args: &ShipArgs) -> Result<Outcome> {
    let dir = &args.project_dir;
    let manifest = read_manifest(dir).ok();
    if manifest.as_ref().is_some_and(|m| m.throwaway) {
        return Err(Error::invalid(
            "this is a throwaway test project and is never published; generate a real one with `launchyard generate`",
        ));
    }
    let name = args
        .name
        .clone()
        .or_else(|| manifest.as_ref().map(|m| m.spec.slug.clone()))
        .or_else(|| {
            dir.canonicalize()
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        })
        .map(|n| names::slugify(&n))
        .ok_or_else(|| Error::invalid("cannot work out a repository name; pass --name"))?;
    let description = args
        .description
        .clone()
        .or_else(|| manifest.as_ref().map(|m| m.spec.description.clone()))
        .ok_or_else(|| {
            Error::invalid("pass --description (this project has no launchyard.json)")
        })?;
    publish::validate_description(&description)?;

    if let (false, Some(cli)) = (args.dry_run, ask) {
        confirm(
            &format!(
                "Create a GitHub repository '{name}' and push {}?",
                dir.display()
            ),
            cli,
            true,
        )?;
    }
    let mut options = ScaffoldOptions::for_dir(dir);
    options.name.clone_from(&name);
    options.description.clone_from(&description);
    options.author.clone_from(&args.author);
    if !args.dry_run {
        scaffold::ensure_essentials(dir, &options)?;
    }
    let audit = diagnostics::audit(
        dir,
        &AuditOptions {
            build: false,
            smoke: false,
            tests: false,
            ..AuditOptions::default()
        },
    );
    if !audit.passed {
        let errors: Vec<String> = audit
            .issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| format!("{}: {}", i.code, i.message))
            .collect();
        return Err(Error::invalid(format!(
            "not publishing, the project has errors: {}",
            errors.join("; ")
        )));
    }
    let spec = RepoSpec {
        name,
        description,
        visibility: visibility(&args.repo),
        owner: args.repo.owner.clone(),
    };
    let report = publish::publish(
        dir,
        &spec,
        &PublishOptions {
            dry_run: args.dry_run,
            ..PublishOptions::default()
        },
    )?;
    let mut lines: Vec<String> = report.commands.iter().map(|c| format!("$ {c}")).collect();
    let summary = if report.executed {
        let url = report
            .url
            .clone()
            .unwrap_or_else(|| report.repository.clone());
        lines.push(url.clone());
        format!("Published {url}")
    } else {
        format!("Dry run for {}: nothing was changed.", report.repository)
    };
    Ok(Outcome::ok("ship", summary, json!(report), lines))
}

fn verify_command(dir: &Path, registry: Option<&Path>) -> Result<Outcome> {
    let registry_path = registry.map(Path::to_path_buf).or_else(|| {
        let default = Registry::default_path(dir);
        default.is_file().then_some(default)
    });
    let registry = registry_path.as_deref().map(Registry::open).transpose()?;
    let result = verify::verify_collection(dir, registry.as_ref())?;
    let mut lines = Vec::new();
    for group in &result.duplicate_names {
        lines.push(format!("same name: {}", group.join(", ")));
    }
    for group in &result.duplicate_code {
        lines.push(format!("same code: {}", group.join(", ")));
    }
    lines.extend(
        result
            .modified
            .iter()
            .map(|p| format!("edited since generation: {p}")),
    );
    lines.extend(result.unreadable.iter().map(|p| format!("unreadable: {p}")));
    lines.extend(
        result
            .unregistered
            .iter()
            .map(|p| format!("not in registry: {p}")),
    );
    if result.is_clean() {
        let summary = format!(
            "{} project(s): all names and code are unique.",
            result.projects
        );
        return Ok(Outcome::ok("verify", summary, json!(result), lines));
    }
    Ok(Outcome {
        result: CommandResult::new(
            "verify",
            false,
            ExitCode::CheckFailed,
            "Problems found.",
            json!(result),
        ),
        lines,
    })
}

fn registry_command(action: &RegistryAction, registry: Option<&Path>) -> Result<Outcome> {
    let path = registry
        .map(Path::to_path_buf)
        .unwrap_or_else(|| Registry::default_path(Path::new(".")));
    let mut registry = Registry::open(&path)?;
    match action {
        RegistryAction::List => {
            let lines: Vec<String> = registry
                .entries()
                .map(|e| format!("{:<32} {:<12} {}", e.name, e.genre, e.path))
                .collect();
            let entries: Vec<_> = registry.entries().collect();
            let summary = format!("{} entr(ies) in {}.", entries.len(), path.display());
            Ok(Outcome::ok(
                "registry",
                summary,
                json!({ "entries": entries }),
                lines,
            ))
        }
        RegistryAction::Reserve { names } => {
            for name in names {
                registry.reserve(name)?;
            }
            registry.save()?;
            let summary = format!("Reserved {} name(s).", names.len());
            Ok(Outcome::ok(
                "registry",
                summary,
                json!({ "reserved": names }),
                Vec::new(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_definition_is_consistent() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }
}
