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
level, your best score is saved, and a game ends when you lose or after at most @@param.turn_limit@@ ticks.
Games are deterministic: the same `--seed` always plays out the same way.
All sounds and the music are synthesized by the program; no audio files are shipped.

## Play

You need [Python](https://www.python.org/downloads/) 3.9 or newer with tkinter, which is included in the
standard installers for Windows and macOS. On Linux install it with `sudo apt install python3-tk`.
Nothing else is needed. In this folder:

```bash
python3 main.py
```

A window opens. @@slot.rules.controls@@ Press `Space` to pause and `M` to mute.
Options: `--seed N` replays a game, `--no-sound` plays silently, `--smoke` runs a quick self check.

## Development

```bash
python3 -m unittest discover -s tests
python3 main.py --smoke
```

## License

MIT, see [LICENSE](LICENSE).
