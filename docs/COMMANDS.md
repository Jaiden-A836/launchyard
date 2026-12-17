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
launchyard generate --genre productivity --count 5 --out ./products
```

| Option | Meaning |
| --- | --- |
| `--genre` | Genre to build (default `arcade`). |
| `--count` | Number of projects (default 3, at most 500). |
| `--seed` | Seed for all random choices (default 42). |
| `--os` | Launch scripts: `windows`, `macos`, `linux` or `all`. |
| `--out` | Output folder (default `./launchyard-output`). |
| `--author` | Copyright holder written to LICENSE. |
| `--registry` | Registry file (default `<out>/.launchyard/registry.json`, or `LAUNCHYARD_REGISTRY`). |
| `--desktop-shell` | Add a local desktop shell to every project. |
| `--verify` | Build and smoke-run every project after creating it. |
| `--ship` | Publish every project as a GitHub repository; needs `--yes`. |
| `--private`, `--owner` | Repository visibility and owner used with `--ship`. |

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
