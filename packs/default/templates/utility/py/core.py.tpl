"""What @@title@@ does and how it reports.

The job is "@@slot.core.name@@" (@@slot.core.desc@@) and results are handled by
"@@slot.pipeline.name@@" (@@slot.pipeline.desc@@). Nothing on disk changes unless
`Options.apply` is set.
"""

import json
import shutil
import time
from pathlib import Path

NOTES_LIMIT = @@param.notes_limit@@
NAME_MAX = @@param.name_max@@
POLL_TICKS = @@param.poll_ticks@@


class Action:
    """One planned or reported step: a move, a rename or a note."""

    def __init__(self, kind, source=None, target=None, text=""):
        self.kind, self.source, self.target, self.text = kind, source, target, text


class Options:
    """Settings of one run."""

    def __init__(self, apply=False, prefix=""):
        self.apply = apply
        self.prefix = prefix


class Report:
    """What a run found and did."""

    def __init__(self):
        self.scanned = 0
        self.actions = []
        self.counts = {}
        self.applied = 0
        self.changes = []

    def count(self, key, amount=1):
        """Add to a named counter."""
        self.counts[key] = self.counts.get(key, 0) + amount


def files_in(root):
    """Regular, non-hidden files directly inside `root`, sorted by name."""
    return sorted(p for p in Path(root).iterdir() if p.is_file() and not p.name.startswith("."))


def format_action(action):
    """One line of text for an action."""
    if action.kind == "note":
        return action.text
    if action.kind == "move":
        return f"move {action.source.name} -> {action.target.parent.name}/{action.target.name}"
    return f"rename {action.source.name} -> {action.target.name}"


def apply_actions(report):
    """Carry out every move and rename, never overwriting an existing file."""
    for action in report.actions:
        if action.kind == "note" or action.target.exists():
            continue
        action.target.parent.mkdir(parents=True, exist_ok=True)
        shutil.move(str(action.source), str(action.target))
        report.applied += 1


@@> core@@


@@> pipeline@@


def run(root, options):
    """Analyze `root`, execute the pipeline and return the finished report."""
    root = Path(root).expanduser()
    if not root.is_dir():
        raise NotADirectoryError(f"{root} is not a folder")
    report = analyze(root, options)
    execute(root, report, options)
    return report


def create_demo(parent):
    """Make a small folder with messy files to try the tool on."""
    folder = Path(parent) / "@@slug@@-demo"
    folder.mkdir(parents=True, exist_ok=True)
    samples = {
        "Holiday Photo 1.PNG": "image",
        "Report FINAL (v2).docx": "document",
        "notes.txt": "2024-01-01 ERROR disk full\n2024-01-01 WARN slow\nok\n",
        "main.py": "print('hi')\n",
        "backup.zip": "zip",
        "server.log": "ERROR boot failed\nWARN retry\n",
    }
    for name, content in samples.items():
        (folder / name).write_text(content, encoding="utf-8")
    return folder
