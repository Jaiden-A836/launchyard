# Architecture

launchyard is one crate with a library and a thin binary. The `cli` feature (on by
default) adds the command line parser; without it the crate is a plain library.

## Data flow of `generate`

```text
Pack (catalog + templates)
        |
        v
roll edition, system, components, tunables, colour shift, name
                                  <-- seeded RNG, Registry (taken names, hashes)
        |
        v
ProjectSpec ----> render (templates + snippets, rustfmt) ----> SourceFile list
        |                                                              |
        |                                              fingerprint (name normalized)
        |                                                              |
        |                                          already registered? --> roll again
        v                                                              |
write files, launchyard.json, scaffold essentials, optional desktop shell
        |
        v
Registry::insert + save (atomic)
```

## Modules

| Module | Responsibility |
| --- | --- |
| `pack` | Loads and validates a catalog (`pack.json`) and its templates. `build.rs` lists the default pack's files and `pack/builtin.rs` embeds them in the binary. |
| `template` | Two-tag template engine: `@@var@@` and `@@> slot@@`. Unknown variables are errors. |
| `render` | Builds the template context from a `ProjectSpec`, renders files, formats Rust with `rustfmt` when available. |
| `factory` | Rolls components, tunables and names, retries on collisions, writes projects, updates the registry. |
| `names` | Name generation, slugs, validation against reserved words and length limits. |
| `fingerprint` | SHA-256 over normalized file content. The project name and its case variants are replaced by placeholders first. |
| `registry` | JSON file of names, combinations and fingerprints, written atomically. |
| `docs` | Converts a README to `docs/index.html` with a small Markdown subset; generated projects get one. |
| `verify` | Recomputes fingerprints from disk for a folder of projects. |
| `scaffold`, `license`, `launchers` | Release files for Rust, Python, Node or generic projects. Never overwrites. |
| `diagnostics` | Essentials, manifest, hardcoded path and secret scans, and build, test and smoke runs through `process`. |
| `bridge` | Generates `examples/desktop_shell.rs`, a std-only local web shell. |
| `publish` | Builds and runs the `git` and `gh` commands for a repository. |
| `process`, `fsutil`, `rng`, `error`, `model` | Shared infrastructure. |

## Design decisions

- **Everything the factory builds is data.** A new genre or component does not
  touch Rust code; see [EXTENDING.md](EXTENDING.md). Packs are validated on load,
  so a missing snippet or an unknown slot fails early with a clear message.
- **Determinism.** All choices come from a SplitMix64 stream derived from
  `(seed, project index)`. The only external input is the registry state, which is
  what lets repeated runs avoid earlier output.
- **Fingerprint on formatted output.** Files are formatted before hashing, so the
  hash describes exactly what is written. `verify` can then detect edits.
- **No shell.** External programs are started with argument lists; names,
  descriptions and paths are never interpolated into a command line.
- **Outward actions are explicit.** Creating a GitHub repository needs `--yes`
  (or a typed confirmation in a terminal) and has a `--dry-run`. `ship` refuses to
  publish a project whose check reports errors, for example a leaked token.
- **Minimal dependencies.** `serde`, `serde_json`, `sha2`, `thiserror`, `toml`,
  and `clap` for the binary. Generated projects have none.

## Generated project layout

```text
Cargo.toml  README.md  LICENSE  CHANGELOG.md  .gitignore  launchyard.json
run.sh  run.bat  .github/workflows/ci.yml  docs/index.html
src/lib.rs  src/main.rs  src/gui.rs  src/app.rs  assets/index.html  tests/
```

Python editions have `main.py`, `pyproject.toml`, a package folder with the rules,
`ui.py` and (for games) `audio.py`, and `tests/`. A genre with a `family` (the arcade kinds) is picked per project from its members, which share a base module.

`launchyard.json` records the spec, the pack version, the files covered by the
fingerprint and the fingerprint itself.

## Known limits

- The registry has no file locking; run one generator per registry file.
- Name checks are local. A name can still exist on crates.io or under another
  GitHub account; `ship` stops if the repository already exists for the signed-in
  account.
- The built-in pack has Rust and Python editions. Other languages (Java, Go) need
  their own templates, snippets and a check in `diagnostics`. `scaffold` and
  `check` also understand Node folders.
- Native tkinter windows cannot be built or screenshotted on a machine without a
  display; the audit runs their tests and a headless `--smoke` run instead.
- Projects made for another system than the one running `dev` or `check` are not
  built there; the audit reports a warning, and CI builds them on the right runner.
