# Changelog

All notable changes to this project are recorded here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.1.0]

### Added

- Rust implementation, replacing the earlier Python prototype.
- Factory that generates Rust projects for three genres (arcade, productivity, utility) from a data-driven pack of components, tunables and templates.
- Uniqueness system: registry of names, component combinations and normalized code fingerprints, plus `verify` to re-check a folder of projects.
- Release toolbox usable as a library: `scaffold`, `check`, `convert` (local desktop shell), `ship` (GitHub repository through `git` and `gh`).
- Machine-readable `--json` output and stable exit codes for every command.
