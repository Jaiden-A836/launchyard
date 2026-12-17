# @@title@@

@@description@@

## How it plays

| Part | Choice | What it does |
| --- | --- | --- |
| Movement | @@slot.movement.name@@ | @@slot.movement.desc@@ |
| Rules | @@slot.rules.name@@ | @@slot.rules.desc@@ |
| Hazards | @@slot.hazard.name@@ | @@slot.hazard.desc@@ |
| Theme | @@slot.theme.name@@ | Accent colour @@slot.theme.accent@@ |

The field is @@param.width@@ by @@param.height@@ cells and a game lasts at most @@param.turn_limit@@ turns.
Games are deterministic: the same `--seed` always plays out the same way.

## Install and play

```bash
cargo run --release
```

Type moves and press Enter: `w a s d` to move, `.` to wait, `q` to quit.
Use `--auto` to watch the computer player, or `--seed N` to replay a game.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

MIT, see [LICENSE](LICENSE).
