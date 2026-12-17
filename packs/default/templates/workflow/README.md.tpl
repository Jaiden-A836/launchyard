# @@title@@

@@description@@

**Works on:** @@platform.label@@. **Edition:** @@edition.label@@.

## What it does

| Part | Choice | What it does |
| --- | --- | --- |
| Tracks | @@slot.domain.name@@ | @@slot.domain.desc@@ |
| Storage | @@slot.storage.name@@ | @@slot.storage.desc@@ (`data/@@slot.storage.file@@`) |
| Search | @@slot.query.name@@ | @@slot.query.desc@@ |
| Theme | @@slot.theme.name@@ | Accent colour @@slot.theme.accent@@ |

## Use

You need [Rust](https://rustup.rs). Then, in this folder:

```bash
cargo run --release
```

Your browser opens the window: type an entry and press Enter, search with the box, delete with the
button. If the browser does not open, copy the address printed in the terminal. Press `Ctrl+C` in
the terminal to quit. The window only listens on `127.0.0.1` and every request needs a random token
that is part of the printed address.

For the terminal, the same list is available as commands:

```bash
cargo run --release -- add "first entry" --tag demo
cargo run --release -- list
cargo run --release -- query demo
cargo run --release -- remove 1
```

Pass `--data FILE` or set `@@upper@@_DATA` to keep the list somewhere else.
Run `cargo run --release -- --help` for every option.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

MIT, see [LICENSE](LICENSE).
