# @@title@@

@@description@@

## What it does

| Part | Choice | What it does |
| --- | --- | --- |
| Tracks | @@slot.domain.name@@ | @@slot.domain.desc@@ |
| Storage | @@slot.storage.name@@ | @@slot.storage.desc@@ (`data/@@slot.storage.file@@`) |
| Search | @@slot.query.name@@ | @@slot.query.desc@@ |
| Theme | @@slot.theme.name@@ | Accent colour @@slot.theme.accent@@ |

## Install and use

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
