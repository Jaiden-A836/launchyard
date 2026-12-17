# Command reference

Every command accepts the global options `--json` (one JSON document with
`command`, `ok`, `exit_code`, `summary`, `data`), `--yes` (skip confirmations)
and `--pack DIR` (use another component pack, or set `LAUNCHYARD_PACK`).

Exit codes: `0` success, `1` unexpected failure, `2` invalid input, `3` a check
found problems.

## launchyard list

Show the genres, components and tunables of the pack.

```bash
launchyard list [--genre arcade]
```

## launchyard generate

Create a batch of projects with unique names and unique code.

```bash
launchyard generate --genre workflow --count 5 --out ./products
```

| Option | Meaning |
| --- | --- |
| `--genre` | Genre to build (default `arcade`). `arcade` is a family: each project is a random `arcade` (collector), `platformer`, `maze` or `runner`; name one of those to build only that kind. |
| `--count` | Number of projects (default 3, at most 500). |
| `--seed` | Seed for all random choices (default 42). |
| `--os` | Systems a project supports: `mixed` (default; most projects run everywhere, some are limited to one system), `all`, `windows`, `macos` or `linux`. |
| `--edition` | Language and window kind: `mixed` (default; weighted by the pack), `rust-web` (Rust, window in your browser) or `python-desktop` (Python, native tkinter window). `launchyard list` shows the editions of each genre. |
| `--out` | Output folder (default `./launchyard-output`). |
| `--author` | Copyright holder written to LICENSE. |
| `--registry` | Registry file (default `<out>/.launchyard/registry.json`, or `LAUNCHYARD_REGISTRY`). |
| `--desktop-shell` | Add a local desktop shell to every project. |
| `--verify` | Build and smoke-run every project after creating it. |
| `--ship` | Publish every project as a GitHub repository; needs `--yes`. |
| `--private`, `--owner` | Repository visibility and owner used with `--ship`. |

## launchyard dev

Make throwaway projects to see whether the tool works. Projects are named
`test1`, `test2`, ... (the lowest free number), use a registry that is never
saved, are marked `"throwaway": true` in `launchyard.json`, are built and tested
with plain unoptimized `cargo` (or `python3 -m unittest` for Python editions), and are deleted afterwards. Projects for a system other than this one are generated and checked but not built. Nothing is created
on GitHub, and `ship` refuses throwaway projects.

```bash
launchyard dev                                   # one project of every genre, then delete them
launchyard dev --genre arcade --count 3 --keep   # keep three games to play
launchyard dev --no-audit --keep                 # generate only, skip build and tests
launchyard dev --clean                           # delete throwaway projects left in ./launchyard-dev
```

Options: `--genre` (repeatable), `--count` per genre, `--seed`, `--os` (default
`all`), `--edition` (default `mixed`), `--out` (default `./launchyard-dev`),
`--keep`, `--no-audit`, `--clean`.

## launchyard docs

Build `docs/index.html` from the project's `README.md`. The page has no scripts
and no external files. Generated projects already include it. An existing page
is kept unless `--force` is given.

```bash
launchyard docs ./my-project [--force]
```

## launchyard check

Check a project: release files, secrets, hardcoded paths, `cargo check`, and a
`--smoke` run. Exit code 3 when errors are found.

```bash
launchyard check ./products/amber-ledger [--tests] [--no-build] [--no-smoke]
```

## launchyard scaffold

Create any missing README, LICENSE, `.gitignore`, changelog, CI workflow and
launch scripts. Existing files are never overwritten. Works for Rust, Python and
Node folders.

```bash
launchyard scaffold ./my-project --author "Ada Lovelace" --description "What it does."
```

Options: `--os`, `--name`, `--description`, `--author`.

## launchyard convert

Add `examples/desktop_shell.rs` to a Rust project: a dependency-free page on
`127.0.0.1` that runs the program with the arguments you type. Run it with
`cargo run --example desktop_shell`. Fails if the file already exists.

```bash
launchyard convert ./my-project [--bin my-tool]
```

## launchyard ship

Initialize git when needed, commit, and run `gh repo create --push`. Refuses to
publish a project whose check reports errors. Needs `--yes` outside a terminal.

```bash
launchyard ship ./my-project --dry-run
launchyard ship ./my-project --yes [--private] [--owner acme] [--name x] [--description "..."]
```

## launchyard ship-all

Publish every project in a folder that has no `origin` remote yet, paced so
GitHub's repository-creation limit is not hit. The queue starts at 3 projects per
batch and grows to 10 while all goes well. When GitHub says "too many
repositories", the batch halves and the wait starts at 5 minutes, doubling up to
30. Other errors (for example a name that is taken) skip that project. Run it
again at any time: finished projects are skipped. `generate --ship` uses the same
queue. Progress is printed to stderr.

```bash
launchyard ship-all ./products --yes [--private] [--owner acme]
```

## launchyard verify

Re-check a folder of generated projects: repeated names, repeated code, projects
edited since generation and projects missing from the registry.

```bash
launchyard verify ./products [--registry ./names.json]
```

## launchyard registry

Inspect or extend the registry of used names. Takes `--registry FILE` (default
`./.launchyard/registry.json`).

### launchyard registry list

List every registered project and reserved name.

```bash
launchyard registry list
```

### launchyard registry reserve

Reserve names so the factory never uses them, for example names that already
exist on crates.io or GitHub.

```bash
launchyard registry reserve amber-ledger frost-desk
```
