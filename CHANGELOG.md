# Changelog

All notable changes to this project are recorded here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added
- Arcade kinds: platformer, maze chase and dodging runner next to the collector, each with three movement, hazard and rules options, lives, levels that speed up, and a saved high score. `--genre arcade` picks a kind per project.
- Sound variation: every project derives a voice from its seed (key, lead wave, three designs per effect, bass, drums, tempo) and gains jump and level-up effects.
- Editions: every genre can be built in more than one language and window kind. Bundled: `rust-web` (browser window) and `python-desktop` (native tkinter window with the same rules, synthesized sound and tests). `generate --edition` and `dev --edition` choose one; `mixed` is the default.
- Platform variation: `generate --os mixed` (default) gives most projects every system and some a single one (macOS, Windows or Linux), with a compile-time guard, CI runners and README text that match.
- Visual variation: a `style` slot per genre (neon, cartoon, ASCII, pixel and blueprint games; soft, sharp, compact, mono and serif tools) and a per-project colour shift on top of the theme.

- Generated projects are now GUI first: a local browser window (loopback only, random token, `Host` check, content security policy) replaces the terminal interface, which stays available for `utility` and `workflow` projects.
- Arcade games synthesize their own sound effects and music from the theme (voice, root note, scale, tempo) and the game seed; no audio files are shipped.
- `launchyard dev`: throwaway test projects named `test<number>`, built and tested unoptimized, removed afterwards, never published.
- `launchyard docs` and a generated `docs/index.html` in every project.
- More themes per genre, and a tick speed tunable for games.

### Changed
- Python windows read keys through press and release events (held keys, tap buffering, key-repeat handling), keep keyboard focus on the game instead of the buttons, and pause when the window loses focus.
- Generated Rust projects build with `opt-level = 2` in debug and thin LTO in release; the arcade page draws from cached sprites with `requestAnimationFrame`, and sounds are synthesized once.
- `dev` and `verify` skip building projects made for another system and say so.

- The `productivity` genre is now `workflow`; `utility` is the general-purpose tools genre.
- The bundled pack is embedded by `build.rs`, so new templates need no registration.

## [0.1.0]

### Added

- Rust implementation, replacing the earlier Python prototype.
- Factory that generates Rust projects for three genres (arcade, productivity, utility) from a data-driven pack of components, tunables and templates.
- Uniqueness system: registry of names, component combinations and normalized code fingerprints, plus `verify` to re-check a folder of projects.
- Release toolbox usable as a library: `scaffold`, `check`, `convert` (local desktop shell), `ship` (GitHub repository through `git` and `gh`).
- Machine-readable `--json` output and stable exit codes for every command.
