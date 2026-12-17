# @@title@@

@@description@@

**Works on:** @@platform.label@@. **Edition:** @@edition.label@@.

## What it does

| Part | Choice | What it does |
| --- | --- | --- |
| Job | @@slot.core.name@@ | @@slot.core.desc@@ |
| Output | @@slot.pipeline.name@@ | @@slot.pipeline.desc@@ |
| Look | @@slot.style.name@@ | @@slot.style.desc@@ |
| Theme | @@slot.theme.name@@ | Accent colour @@slot.theme.accent@@ |

## Use

You need [Python](https://www.python.org/downloads/) 3.9 or newer with tkinter, which is included in the
standard installers for Windows and macOS. On Linux install it with `sudo apt install python3-tk`.
Nothing else is needed. In this folder:

```bash
python3 main.py
```

A window opens. Pick a folder (or press "Use a demo folder"), press Preview to see what would happen,
then press Apply to make the changes. Nothing changes before you press Apply.

For the terminal:

```bash
python3 main.py ./some-folder            # preview, changes nothing
python3 main.py --apply ./some-folder    # carry out the changes
```

Run `python3 main.py --help` for every option.

## Development

```bash
python3 -m unittest discover -s tests
python3 main.py --smoke
```

## License

MIT, see [LICENSE](LICENSE).
