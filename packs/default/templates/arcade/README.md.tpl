# @@title@@

@@description@@

**Works on:** @@platform.label@@. **Edition:** @@edition.label@@.

## How it plays

| Part | Choice | What it does |
| --- | --- | --- |
| Movement | @@slot.movement.name@@ | @@slot.movement.desc@@ |
| Rules | @@slot.rules.name@@ | @@slot.rules.desc@@ |
| Hazards | @@slot.hazard.name@@ | @@slot.hazard.desc@@ |
| Look | @@slot.style.name@@ | @@slot.style.desc@@ |
| Theme | @@slot.theme.name@@ | Accent colour @@slot.theme.accent@@ |

@@slot.rules.intro@@ The field is @@param.width@@ by @@param.height@@ cells. The game gets faster with every
level, your best score is kept in the browser, and a game ends when you lose or after at most
@@param.turn_limit@@ ticks. Games are deterministic: the same `--seed` always plays out the same way.
All sounds and the music are synthesized by the program at start-up; no audio files are shipped.

## Play

You need [Rust](https://rustup.rs). Then, in this folder:

```bash
cargo run --release
```

Your browser opens the game. @@slot.rules.controls@@ Press `Space` to pause and `M` to
mute. On-screen buttons work too. If the browser does not open, copy the address printed in the
terminal. Press `Ctrl+C` in the terminal to quit.

Options: `--seed N` replays a game, `--port N` fixes the port, `--no-open` only prints the address,
`--smoke` runs a quick self check and prints a JSON summary.

The window listens on `127.0.0.1` only and every request needs a random token printed in the address.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

MIT, see [LICENSE](LICENSE).
