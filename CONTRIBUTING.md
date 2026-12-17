# Contributing

Bug reports and pull requests are welcome.

## Setup

```bash
git clone https://github.com/Jaiden-A836/launchyard
cd launchyard
cargo test
```

Rust 1.85 or newer. Generated-project tests call `cargo`, `rustfmt` and `clippy`,
so install them with `rustup component add rustfmt clippy`.

## Before opening a pull request

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Guidelines

- Keep modules focused; module files use `src/name.rs` with children in `src/name/`
  (no `mod.rs`).
- Public items need documentation (`missing_docs` is on).
- New behavior needs a test. Behavior that touches generated projects belongs in
  `tests/generated_projects.rs`.
- Changes to packs or templates must keep generated projects clippy- and
  rustfmt-clean; see [docs/EXTENDING.md](docs/EXTENDING.md).
- Do not add network calls or dependencies to generated projects.

## Reporting security issues

Open a private security advisory on GitHub instead of a public issue.
