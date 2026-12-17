# @@title@@

@@description@@

## What it does

| Part | Choice | What it does |
| --- | --- | --- |
| Job | @@slot.core.name@@ | @@slot.core.desc@@ |
| Output | @@slot.pipeline.name@@ | @@slot.pipeline.desc@@ |
| Theme | @@slot.theme.name@@ | Accent colour @@slot.theme.accent@@ |

## Install and use

```bash
cargo run --release -- ./some-folder          # preview, changes nothing
cargo run --release -- --apply ./some-folder  # carry out the changes
```

Nothing on disk is modified unless `--apply` is given. Run
`cargo run --release -- --help` for every option.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

MIT, see [LICENSE](LICENSE).
