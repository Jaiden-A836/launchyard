# @@title@@

@@description@@

**Works on:** @@platform.label@@. **Edition:** @@edition.label@@.

## What it does

| Part | Choice | What it does |
| --- | --- | --- |
| Job | @@slot.core.name@@ | @@slot.core.desc@@ |
| Output | @@slot.pipeline.name@@ | @@slot.pipeline.desc@@ |
| Theme | @@slot.theme.name@@ | Accent colour @@slot.theme.accent@@ |

## Use

You need [Rust](https://rustup.rs). Then, in this folder:

```bash
cargo run --release
```

Your browser opens the window. Pick a folder (or press "Try a demo folder"), then press the button to
see what would happen. Nothing changes until you tick the box to change the files. If the browser
does not open, copy the address printed in the terminal. Press `Ctrl+C` in the terminal to quit.

For the terminal:

```bash
cargo run --release -- ./some-folder          # preview, changes nothing
cargo run --release -- --apply ./some-folder  # carry out the changes
```

Run `cargo run --release -- --help` for every option.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

MIT, see [LICENSE](LICENSE).
