# launchyard

Mass-produce small, distinct, commercial-ready Rust projects, publish each one to GitHub in a single step, and reuse the same release tooling as a library in your own projects.

launchyard has two sides:

- **A factory.** Pick a genre (arcade game, productivity tool, developer utility) and launchyard writes complete projects. Every project gets its own name and its own code, plus a README, MIT license, changelog, CI workflow, launch scripts and tests. A registry guarantees that no name and no code is ever produced twice.
- **A toolbox.** The release steps work on any project: fill in missing release files, scan for secrets and portability problems, build and smoke-test, add a local desktop shell, and create the GitHub repository. All of it is a Rust library you can import.

Generated projects have no dependencies, build with plain `cargo`, pass `cargo fmt --check`, `cargo clippy -- -D warnings` and their own tests, and are different from each other in structure, not only in name.

## Install

```bash
cargo install --git https://github.com/Jaiden-A836/launchyard
```

Or build from a checkout:

```bash
cargo build --release   # binary at target/release/launchyard
```

Requires Rust 1.85 or newer. Publishing needs `git` and the GitHub CLI (`gh`, signed in with `gh auth login`).

## Quick start

```bash
# See what can be built
launchyard list

# Make five distinct productivity tools
launchyard generate --genre productivity --count 5 --out ./products

# Build and smoke-run each one as it is created
launchyard generate --genre arcade --count 3 --out ./products --verify

# Publish a project as a public GitHub repository (preview first)
launchyard ship ./products/amber-ledger --dry-run
launchyard ship ./products/amber-ledger --yes
```

Idea to public repository in one line:

```bash
launchyard generate --genre utility --count 1 --out ./products --verify --ship --yes
```

## Commands

| Command | What it does |
| --- | --- |
| `launchyard list` | Show genres, components and tunables of the pack. |
| `launchyard generate` | Create a batch of unique projects. Options: `--genre`, `--count`, `--seed`, `--os`, `--out`, `--author`, `--registry`, `--desktop-shell`, `--verify`, `--ship`, `--private`, `--owner`. |
| `launchyard check <dir>` | Check a project: release files, secrets, hardcoded paths, `cargo check`, optional tests (`--tests`) and a `--smoke` run. Exit code 3 when problems are found. |
| `launchyard scaffold <dir>` | Create any missing README, LICENSE, `.gitignore`, changelog, CI workflow and launch scripts. Never overwrites a file. |
| `launchyard convert <dir>` | Add a dependency-free local desktop shell (`examples/desktop_shell.rs`) that runs the project from a browser page on `127.0.0.1`. |
| `launchyard ship <dir>` | Initialize git, commit, and run `gh repo create --push`. `--dry-run` prints the commands. Needs `--yes` outside a terminal. |
| `launchyard verify <dir>` | Re-check a folder of generated projects: duplicate names, duplicate code, edited projects, projects missing from the registry. |
| `launchyard registry list` / `launchyard registry reserve <name>...` | Inspect the registry or reserve names the factory must never use. |

Every option is described in [docs/COMMANDS.md](docs/COMMANDS.md).

Global options: `--json` prints one JSON document (`command`, `ok`, `exit_code`, `summary`, `data`) for scripts and AI agents, `--yes` skips confirmations, `--pack DIR` uses another component pack.

Exit codes: `0` success, `1` unexpected failure, `2` invalid input, `3` a check found problems.

## How uniqueness works

Mass production only has value if the products are not copies of each other. launchyard enforces this at three levels, using a registry file (`<out>/.launchyard/registry.json`, or `--registry`):

1. **Names.** Names are compared ignoring case, `-` and `_`, and are checked against the registry and the output folder. When all adjective-noun pairs are taken, a pronounceable suffix keeps the space open-ended.
2. **Combinations.** The factory first looks for a component combination that was never produced and only repeats one when every combination is used.
3. **Code.** Each project's files are hashed with the project name normalized away (SHA-256). A project whose hash is already registered is thrown away and rolled again. Numeric tunables (field size, limits, speeds) make repeated combinations differ.

Output is deterministic: the same seed and the same registry state give the same projects. `verify` recomputes the hashes from disk, so copied or edited projects are caught later too.

## Use it as a library

```toml
[dependencies]
launchyard = { git = "https://github.com/Jaiden-A836/launchyard", default-features = false }
```

`default-features = false` leaves out the command line parser. Generate projects:

```rust
use launchyard::{Factory, GenerateOptions, Pack, Registry};

let pack = Pack::builtin()?;
let mut registry = Registry::open(&Registry::default_path(out.as_ref()))?;
let mut options = GenerateOptions::new("utility", &out);
options.count = 3;
let projects = Factory::new(&pack, &mut registry).generate(&options)?;
```

Or use the release tools on a project you already have:

```rust
use launchyard::scaffold::{ensure_essentials, ScaffoldOptions};
use launchyard::diagnostics::{audit, AuditOptions};
use launchyard::publish::{publish, PublishOptions, RepoSpec, Visibility};

ensure_essentials(dir, &ScaffoldOptions::for_dir(dir))?;
let report = audit(dir, &AuditOptions::default());
assert!(report.passed);
publish(dir, &RepoSpec {
    name: "my-tool".into(),
    description: "What it does.".into(),
    visibility: Visibility::Public,
    owner: None,
}, &PublishOptions { dry_run: true, ..Default::default() })?;
```

Runnable versions are in [`examples/`](examples). Module overview:

| Module | Purpose |
| --- | --- |
| `factory`, `pack`, `render`, `template` | Generate projects from a data-driven pack. |
| `registry`, `names`, `fingerprint`, `verify` | Keep names and code unique. |
| `scaffold`, `license`, `launchers` | Release files for any project (Rust, Python, Node, other). |
| `diagnostics` | Release checks, secret scan, build and smoke runs. |
| `bridge` | Local desktop shell for command line programs. |
| `publish` | `git` and `gh` repository creation. |

## Extend it

Genres, components, tunables and file templates live in a pack folder, not in the Rust code. Add a component by dropping a snippet file and a catalog entry, or build a whole new pack and pass it with `--pack`. See [docs/EXTENDING.md](docs/EXTENDING.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The test suite includes builds of real generated projects (formatting, clippy, tests and a smoke run), so a full run takes about a minute.

## License

MIT, see [LICENSE](LICENSE).
