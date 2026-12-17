# @@title@@

@@description@@

**Works on:** @@platform.label@@. **Edition:** @@edition.label@@.

## What it does

| Part | Choice | What it does |
| --- | --- | --- |
| Keeps | @@slot.domain.name@@ | @@slot.domain.desc@@ |
| Saves as | @@slot.storage.name@@ | @@slot.storage.desc@@ |
| Search | @@slot.query.name@@ | @@slot.query.desc@@ |
| Look | @@slot.style.name@@ | @@slot.style.desc@@ |
| Theme | @@slot.theme.name@@ | Accent colour @@slot.theme.accent@@ |

## Use

You need [Python](https://www.python.org/downloads/) 3.9 or newer with tkinter, which is included in the
standard installers for Windows and macOS. On Linux install it with `sudo apt install python3-tk`.
Nothing else is needed. In this folder:

```bash
python3 main.py
```

A window opens. Type an entry, press Add, and use the search box to find entries again.
Your data is saved in a folder named `.@@slug@@` in your home folder; use `--data FOLDER` to change it.

For the terminal:

```bash
python3 main.py add "my first entry" --tag demo
python3 main.py list
python3 main.py remove 1
```

Run `python3 main.py --help` for every option.

## Development

```bash
python3 -m unittest discover -s tests
python3 main.py --smoke
```

## License

MIT, see [LICENSE](LICENSE).
