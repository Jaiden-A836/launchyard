"""What @@title@@ keeps and how it saves it.

It manages "@@slot.domain.name@@" (@@slot.domain.desc@@), stores them as
"@@slot.storage.name@@" (@@slot.storage.desc@@) and finds them with
"@@slot.query.name@@" (@@slot.query.desc@@).
"""

import json
import os
import tempfile
from pathlib import Path

TITLE_MAX = @@param.title_max@@
TAG_MAX = @@param.tag_max@@
LIST_LIMIT = @@param.list_limit@@
DATA_FILE = "@@slot.storage.file@@"


class StoreError(Exception):
    """The data file is damaged or a value is not acceptable."""


def clean(text, limit):
    """Collapse control characters and repeated spaces, then cut to `limit`."""
    spaced = "".join(" " if not c.isprintable() else c for c in text)
    return " ".join(spaced.split())[:limit].rstrip()


@@> domain@@


class Item:
    """One entry of the list."""

    def __init__(self, id, title, tag, priority):
        self.id, self.title, self.tag, self.priority = id, title, tag, priority

    @classmethod
    def new(cls, id, title, tag, priority):
        """Build a checked entry; an empty tag becomes the default tag."""
        title = clean(title, TITLE_MAX)
        if not title:
            raise StoreError("the title must not be empty")
        if not 0 <= priority <= MAX_PRIORITY:
            raise StoreError(f"{PRIORITY_LABEL} must be between 0 and {MAX_PRIORITY}")
        tag = clean(tag.lstrip("#"), TAG_MAX) or DEFAULT_TAG
        return cls(id, title, tag, priority)


@@> storage@@


@@> query@@


class Store:
    """The list on disk, one file inside a data folder."""

    def __init__(self, folder):
        self.path = Path(folder) / DATA_FILE

    def load(self):
        """All entries; an empty list when nothing was saved yet."""
        if not self.path.exists():
            return []
        return decode(self.path.read_text(encoding="utf-8"))

    def save(self, items):
        """Write the list in one step, so a crash never leaves half a file."""
        self.path.parent.mkdir(parents=True, exist_ok=True)
        handle, name = tempfile.mkstemp(dir=self.path.parent)
        with os.fdopen(handle, "w", encoding="utf-8") as out:
            out.write(encode(items))
        os.replace(name, self.path)

    def add(self, title, tag="", priority=None):
        """Add an entry and return it."""
        items = self.load()
        priority = DEFAULT_PRIORITY if priority is None else priority
        item = Item.new(max((i.id for i in items), default=0) + 1, title, tag, priority)
        self.save([*items, item])
        return item

    def remove(self, item_id):
        """Remove an entry by number; return whether it existed."""
        items = self.load()
        kept = [i for i in items if i.id != item_id]
        if len(kept) == len(items):
            return False
        self.save(kept)
        return True

    def find(self, arg):
        """Entries matching `arg` using this tool's query."""
        return query(self.load(), arg)
