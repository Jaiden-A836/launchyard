"""Window of @@title@@, built with tkinter, which is part of Python."""

import tkinter as tk
from tkinter import messagebox, ttk

from . import store as data

ACCENT, BG, DANGER, TEXT = "@@slot.theme.accent@@", "@@slot.theme.bg@@", "@@slot.theme.danger@@", "@@slot.theme.text@@"
STYLE = "@@slot.style.id@@"
FAMILY = {"soft": "Helvetica", "sharp": "Arial", "compact": "Helvetica", "mono": "Courier", "serif": "Georgia"}.get(STYLE, "Helvetica")
PAD = {"soft": 14, "sharp": 10, "compact": 5, "mono": 10, "serif": 16}.get(STYLE, 10)


def blend(base, top, amount):
    """Mix two #rrggbb colours; `amount` is the share of `top`."""
    mixed = (int(base[i:i + 2], 16) * (1 - amount) + int(top[i:i + 2], 16) * amount for i in (1, 3, 5))
    return "#%02x%02x%02x" % tuple(round(v) for v in mixed)


CARD = blend(BG, TEXT, 0.1)


class ListWindow:
    """Add entries, search them and remove them."""

    def __init__(self, root, store):
        self.root, self.store = root, store
        root.title("@@title@@")
        root.configure(bg=BG)
        root.minsize(640, 520)
        tk.Label(root, text="@@title@@", fg=ACCENT, bg=BG, font=(FAMILY, 22, "bold")).pack(anchor="w", padx=PAD * 1.5, pady=(PAD, 0))
        tk.Label(root, text=f"Your {data.NOUN}s are saved in {store.path}", fg=TEXT, bg=BG, font=(FAMILY, 10)).pack(anchor="w", padx=PAD * 1.5)
        form = tk.Frame(root, bg=CARD, padx=PAD, pady=PAD)
        form.pack(fill="x", padx=PAD * 1.5, pady=PAD)
        self.title, self.tag, self.priority = tk.StringVar(), tk.StringVar(), tk.StringVar(value=str(data.DEFAULT_PRIORITY))
        for column, (label, var, width) in enumerate(((f"New {data.NOUN}", self.title, 28), ("Tag", self.tag, 10), (data.PRIORITY_LABEL.capitalize(), self.priority, 6))):
            tk.Label(form, text=label, fg=TEXT, bg=CARD, font=(FAMILY, 10)).grid(row=0, column=column, sticky="w")
            entry = tk.Entry(form, textvariable=var, width=width)
            entry.grid(row=1, column=column, padx=(0, 6))
        tk.Button(form, text="Add", command=self.add, fg=BG, bg=ACCENT, highlightbackground=CARD).grid(row=1, column=3)
        search = tk.Frame(root, bg=BG)
        search.pack(fill="x", padx=PAD * 1.5)
        tk.Label(search, text=data.QUERY_HELP, fg=TEXT, bg=BG, font=(FAMILY, 10)).pack(anchor="w")
        self.search = tk.StringVar()
        tk.Entry(search, textvariable=self.search, width=30).pack(side="left", pady=4)
        tk.Button(search, text="Search", command=self.refresh, highlightbackground=BG).pack(side="left", padx=6)
        tk.Button(search, text="Show all", command=self.clear, highlightbackground=BG).pack(side="left")
        self.list = tk.Listbox(root, bg=CARD, fg=TEXT, selectbackground=ACCENT, selectforeground=BG, relief="flat", font=("Courier", 12), activestyle="none")
        self.list.pack(fill="both", expand=True, padx=PAD * 1.5, pady=PAD)
        tk.Button(root, text="Remove the selected entry", command=self.remove, fg=DANGER, highlightbackground=BG).pack(pady=(0, PAD))
        self.items = []
        self.message = tk.StringVar()
        tk.Label(root, textvariable=self.message, fg=TEXT, bg=BG, font=(FAMILY, 10)).pack(pady=(0, PAD))
        root.bind("<Return>", lambda _event: self.add())
        self.refresh()

    def refresh(self):
        try:
            self.items = self.store.find(self.search.get())
        except data.StoreError as error:
            self.message.set(f"Something went wrong: {error}")
            self.items = []
        self.list.delete(0, "end")
        for item in self.items[: data.LIST_LIMIT]:
            self.list.insert("end", data.describe(item))
        if not self.items:
            self.list.insert("end", f"No {data.NOUN}s yet. Type one above and press Add.")

    def clear(self):
        self.search.set("")
        self.refresh()

    def add(self):
        try:
            priority = int(self.priority.get() or data.DEFAULT_PRIORITY)
            item = self.store.add(self.title.get(), self.tag.get(), priority)
        except (ValueError, data.StoreError) as error:
            self.message.set(f"Not added: {error}")
            return
        self.title.set("")
        self.message.set(f"Added: {data.describe(item)}")
        self.refresh()

    def remove(self):
        selection = self.list.curselection()
        if not selection or selection[0] >= len(self.items):
            self.message.set(f"Select a {data.NOUN} first.")
            return
        item = self.items[selection[0]]
        if messagebox.askyesno("Remove", f"Remove {data.describe(item)}?"):
            self.store.remove(item.id)
            self.refresh()


def run(store):
    """Open the window and wait until it is closed."""
    root = tk.Tk()
    ListWindow(root, store)
    root.mainloop()
