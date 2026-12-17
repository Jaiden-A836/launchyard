"""Window of @@title@@, built with tkinter, which is part of Python."""

import tkinter as tk
from pathlib import Path
from tkinter import filedialog, messagebox, scrolledtext

from . import core

ACCENT, BG, TEXT = "@@slot.theme.accent@@", "@@slot.theme.bg@@", "@@slot.theme.text@@"


def blend(base, top, amount):
    """Mix two #rrggbb colours; `amount` is the share of `top`."""
    mixed = (int(base[i:i + 2], 16) * (1 - amount) + int(top[i:i + 2], 16) * amount for i in (1, 3, 5))
    return "#%02x%02x%02x" % tuple(round(v) for v in mixed)


CARD = blend(BG, TEXT, 0.1)
FAMILY = {"soft": "Helvetica", "sharp": "Arial", "compact": "Helvetica", "mono": "Courier", "serif": "Georgia"}.get("@@slot.style.id@@", "Helvetica")
PAD = {"soft": 16, "sharp": 12, "compact": 6, "mono": 12, "serif": 18}.get("@@slot.style.id@@", 12)


class ToolWindow:
    """Pick a folder, preview the plan, then apply it."""

    def __init__(self, root):
        self.root = root
        root.title("@@title@@")
        root.configure(bg=BG)
        root.minsize(620, 520)
        tk.Label(root, text="@@title@@", fg=ACCENT, bg=BG, font=(FAMILY, 22, "bold")).pack(anchor="w", padx=PAD * 1.5, pady=(PAD, 0))
        tk.Label(root, text=f"Job: {core.TASK}.  Mode: {core.MODE}.", fg=TEXT, bg=BG, font=(FAMILY, 11), wraplength=580, justify="left").pack(anchor="w", padx=PAD * 1.5)
        card = tk.Frame(root, bg=CARD, padx=PAD, pady=PAD)
        card.pack(fill="x", padx=PAD * 1.5, pady=PAD)
        tk.Label(card, text="1. Choose a folder", fg=TEXT, bg=CARD, font=(FAMILY, 12, "bold")).grid(row=0, column=0, sticky="w")
        self.folder = tk.StringVar()
        tk.Entry(card, textvariable=self.folder, width=48).grid(row=1, column=0, sticky="ew", pady=4)
        tk.Button(card, text="Browse...", command=self.browse, highlightbackground=CARD).grid(row=1, column=1, padx=4)
        tk.Button(card, text="Use a demo folder", command=self.demo, highlightbackground=CARD).grid(row=1, column=2)
        self.prefix = tk.StringVar()
        tk.Label(card, text="Optional name prefix (used by renamers)", fg=TEXT, bg=CARD, font=(FAMILY, 10)).grid(row=2, column=0, sticky="w", pady=(6, 0))
        tk.Entry(card, textvariable=self.prefix, width=20).grid(row=3, column=0, sticky="w")
        card.columnconfigure(0, weight=1)
        bar = tk.Frame(root, bg=BG)
        bar.pack(fill="x", padx=PAD * 1.5)
        tk.Label(bar, text="2.", fg=TEXT, bg=BG, font=(FAMILY, 12, "bold")).pack(side="left")
        tk.Button(bar, text="Preview (changes nothing)", command=lambda: self.run(False), highlightbackground=BG).pack(side="left", padx=6)
        tk.Label(bar, text="3.", fg=TEXT, bg=BG, font=(FAMILY, 12, "bold")).pack(side="left", padx=(12, 0))
        tk.Button(bar, text="Apply the changes", command=lambda: self.run(True), fg=BG, bg=ACCENT, highlightbackground=BG).pack(side="left", padx=6)
        self.output = scrolledtext.ScrolledText(root, height=16, bg=CARD, fg=TEXT, insertbackground=TEXT, relief="flat", font=("Courier", 11))
        self.output.pack(fill="both", expand=True, padx=PAD * 1.5, pady=PAD)
        self.show("Choose a folder, or press 'Use a demo folder', then press Preview.\nNothing is changed until you press Apply.")

    def show(self, text):
        self.output.delete("1.0", "end")
        self.output.insert("end", text)

    def browse(self):
        chosen = filedialog.askdirectory()
        if chosen:
            self.folder.set(chosen)

    def demo(self):
        self.folder.set(str(core.create_demo(Path.home())))
        self.show("A demo folder with a few messy files was created. Press Preview to see the plan.")

    def run(self, apply):
        if apply and not messagebox.askyesno("Apply changes", "Files in this folder will be changed. Continue?"):
            return
        try:
            report = core.run(self.folder.get().strip() or ".", core.Options(apply=apply, prefix=self.prefix.get()))
        except (OSError, ValueError) as error:
            self.show(f"Something went wrong: {error}")
            return
        self.show(core.render(report))


def run():
    """Open the window and wait until it is closed."""
    root = tk.Tk()
    ToolWindow(root)
    root.mainloop()
