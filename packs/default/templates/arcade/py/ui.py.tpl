"""Window of @@title@@, built with tkinter, which is part of Python."""

import math
import tkinter as tk
from pathlib import Path

from . import game as rules
from .audio import SoundPlayer

STYLE = "@@slot.style.id@@"
ACCENT, BG, DANGER, TEXT = "@@slot.theme.accent@@", "@@slot.theme.bg@@", "@@slot.theme.danger@@", "@@slot.theme.text@@"
FONT_FAMILY = {
    "neon": "Menlo",
    "cartoon": "Trebuchet MS",
    "ascii": "Courier",
    "pixel": "Courier New",
    "blueprint": "Avenir Next",
}.get(STYLE, "Courier")
CELL = max(14, min(40, 900 // rules.WIDTH, 460 // rules.HEIGHT))
BEST_FILE = Path.home() / ".@@slug@@-best"
KEYS = {
    "Up": "up", "w": "up", "W": "up",
    "Down": "down", "s": "down", "S": "down",
    "Left": "left", "a": "left", "A": "left",
    "Right": "right", "d": "right", "D": "right",
    "period": "wait",
}
PIXELS = {
    "player": ("..1111..", ".111111.", "11.11.11", "11111111", "11111111", "1.1111.1", "1......1", ".1....1."),
    "hazard": ("1......1", ".1....1.", "..1..1..", "...11...", "...11...", "..1..1..", ".1....1.", "1......1"),
    "target": ("...11...", "..1111..", ".111111.", "11111111", "11111111", ".111111.", "..1111..", "...11..."),
    "bonus": ("..1111..", ".111111.", "11111111", "11111111", "11111111", "11111111", ".111111.", "..1111.."),
}
RELEASE_DELAY_MS = 40


def star(cx, cy, outer, inner, points=5):
    """Corner coordinates of a star centred on (cx, cy)."""
    coords = []
    for i in range(points * 2):
        angle = -math.pi / 2 + i * math.pi / points
        radius = outer if i % 2 == 0 else inner
        coords += [cx + math.cos(angle) * radius, cy + math.sin(angle) * radius]
    return coords


def load_best():
    """The best score saved by an earlier game, or 0."""
    try:
        return int(BEST_FILE.read_text().strip())
    except (OSError, ValueError):
        return 0


def save_best(score):
    """Remember the best score; a read-only home folder is not an error."""
    try:
        BEST_FILE.write_text(str(score))
    except OSError:
        pass


class GameWindow:
    """The playing field, the score line and the buttons."""

    def __init__(self, root, seed, sound=True):
        self.root = root
        self.seed = seed
        self.sound = SoundPlayer(seed, enabled=sound)
        self.game = rules.Game(seed)
        self.mode = "ready"
        self.best = load_best()
        self.down = []            # keys that are held, oldest first
        self.releasing = {}       # key -> pending release timer
        self.keys_down = set()    # key names that are currently held
        self.tapped = None        # a key pressed and released between two ticks
        self.after_id = None
        self.static_key = None
        root.title("@@title@@")
        root.configure(bg=BG)
        root.resizable(False, False)
        tk.Label(root, text="@@title@@", fg=ACCENT, bg=BG, font=(FONT_FAMILY, 20, "bold")).pack(pady=(10, 0))
        tk.Label(root, text="@@slot.rules.name@@ - @@slot.movement.name@@ - @@slot.hazard.name@@", fg=TEXT, bg=BG, font=(FONT_FAMILY, 10)).pack()
        self.hud = tk.StringVar()
        tk.Label(root, textvariable=self.hud, fg=ACCENT, bg=BG, font=(FONT_FAMILY, 13, "bold")).pack(pady=6)
        self.canvas = tk.Canvas(
            root, width=rules.WIDTH * CELL, height=rules.HEIGHT * CELL, bg=BG,
            highlightthickness=3, highlightbackground=ACCENT, takefocus=1,
        )
        self.canvas.pack(padx=14)
        bar = tk.Frame(root, bg=BG)
        bar.pack(pady=8)
        self.start_button = self._button(bar, "Start", self.begin, primary=True)
        self._button(bar, "Pause", self.toggle_pause)
        self._button(bar, "New game", self.restart)
        self.mute_button = self._button(bar, "Sound: on" if sound else "Sound: off", self.toggle_sound)
        tk.Label(root, text="@@slot.rules.controls@@ Space pauses, M mutes.", fg=TEXT, bg=BG, font=(FONT_FAMILY, 10), wraplength=rules.WIDTH * CELL).pack(pady=(0, 10))
        # Keys are caught on the whole window, so it does not matter which widget has the focus.
        root.bind_all("<KeyPress>", self.on_press)
        root.bind_all("<KeyRelease>", self.on_release)
        root.bind("<FocusOut>", self.on_focus_out)
        root.protocol("WM_DELETE_WINDOW", self.close)
        self.draw()
        self.overlay("@@title@@", "@@slot.rules.intro@@\nPress Start or Enter.")
        root.update_idletasks()
        root.lift()
        root.focus_force()
        self.canvas.focus_set()

    def _button(self, parent, label, command, primary=False):
        """A button that never takes the keyboard focus, so Space and Enter keep working for the game."""
        def run():
            command()
            self.canvas.focus_set()

        button = tk.Button(
            parent, text=label, command=run, highlightbackground=BG, takefocus=0,
            fg=BG if primary else TEXT, bg=ACCENT if primary else BG, activebackground=ACCENT,
        )
        button.pack(side="left", padx=4)
        return button

    # -- drawing ----------------------------------------------------------------------

    def cell_box(self, x, y):
        return x * CELL, y * CELL, (x + 1) * CELL, (y + 1) * CELL

    def draw_static(self):
        """The grid and the walls; redrawn only when a new level changes the walls."""
        key = (len(self.game.walls), hash(frozenset(self.game.walls)))
        if key == self.static_key:
            return
        self.static_key = key
        self.canvas.delete("static")
        w, h = rules.WIDTH, rules.HEIGHT
        if STYLE == "ascii":
            for y in range(h):
                for x in range(w):
                    self.canvas.create_text((x + 0.5) * CELL, (y + 0.5) * CELL, text=".", fill=TEXT, font=(FONT_FAMILY, max(CELL // 2, 6)), tags="static")
        else:
            grid = ACCENT if STYLE == "blueprint" else "#2a2a2a"
            for x in range(w + 1):
                self.canvas.create_line(x * CELL, 0, x * CELL, h * CELL, fill=grid, tags="static")
            for y in range(h + 1):
                self.canvas.create_line(0, y * CELL, w * CELL, y * CELL, fill=grid, tags="static")
        for x, y in self.game.walls:
            self.wall(x, y)
        self.canvas.tag_lower("static")

    def wall(self, x, y):
        c, tag = self.canvas, "static"
        x0, y0, x1, y1 = self.cell_box(x, y)
        if STYLE == "ascii":
            c.create_text((x0 + x1) / 2, (y0 + y1) / 2, text="#", fill=ACCENT, font=(FONT_FAMILY, int(CELL * 0.7), "bold"), tags=tag)
        elif STYLE == "pixel":
            unit = CELL / 8
            for row in range(8):
                if row % 4 == 3:
                    continue
                for col in range(8):
                    if (col + (row // 4 % 2) * 4) % 8 == 7:
                        continue
                    c.create_rectangle(x0 + col * unit, y0 + row * unit, x0 + (col + 1) * unit, y0 + (row + 1) * unit, fill=ACCENT, width=0, tags=tag)
        elif STYLE == "blueprint":
            c.create_rectangle(x0 + 1, y0 + 1, x1 - 1, y1 - 1, outline=ACCENT, tags=tag)
            c.create_line(x0 + 1, y1 - 1, x1 - 1, y0 + 1, fill=ACCENT, tags=tag)
        elif STYLE == "cartoon":
            c.create_rectangle(x0 + 1, y0 + 1, x1 - 1, y1 - 1, fill=ACCENT, outline=BG, width=2, tags=tag)
        else:
            c.create_rectangle(x0 + 1, y0 + 1, x1 - 1, y1 - 1, fill="", outline=ACCENT, width=2, tags=tag)
            c.create_rectangle(x0 + 3, y0 + 3, x1 - 3, y1 - 3, fill=ACCENT, stipple="gray25", width=0, tags=tag)

    def shape(self, kind, x, y, colour=None):
        """Draw a player, hazard, target, bonus item or goal in the current style."""
        c, cx, cy, r = self.canvas, (x + 0.5) * CELL, (y + 0.5) * CELL, CELL * 0.34
        colour = colour or {"player": ACCENT, "hazard": DANGER, "target": TEXT, "bonus": ACCENT, "goal": ACCENT}[kind]
        tag = "dynamic"
        if kind == "goal":
            if STYLE == "ascii":
                c.create_text(cx, cy, text="F", fill=colour, font=(FONT_FAMILY, int(CELL * 0.7), "bold"), tags=tag)
            else:
                c.create_line(cx - r * 0.7, cy + r * 1.1, cx - r * 0.7, cy - r * 1.1, fill=colour, width=2, tags=tag)
                c.create_polygon(cx - r * 0.7, cy - r * 1.1, cx + r * 0.9, cy - r * 0.45, cx - r * 0.7, cy + r * 0.2, fill=colour if STYLE != "blueprint" else "", outline=colour, tags=tag)
            return
        if STYLE == "ascii":
            glyph = {"player": "@", "hazard": "X", "target": "*", "bonus": "O"}[kind]
            c.create_text(cx, cy, text=glyph, fill=colour, font=(FONT_FAMILY, int(CELL * 0.7), "bold"), tags=tag)
        elif STYLE == "pixel":
            unit = CELL / 8
            for row, line in enumerate(PIXELS[kind]):
                for col, on in enumerate(line):
                    if on == "1":
                        c.create_rectangle(x * CELL + col * unit, y * CELL + row * unit, x * CELL + (col + 1) * unit, y * CELL + (row + 1) * unit, fill=colour, width=0, tags=tag)
        elif STYLE == "cartoon":
            if kind == "player":
                c.create_oval(cx - r * 1.15, cy - r * 1.15, cx + r * 1.15, cy + r * 1.15, fill=colour, outline=BG, width=3, tags=tag)
                for side in (-1, 1):
                    c.create_oval(cx + side * r * 0.4 - 2, cy - r * 0.3 - 2, cx + side * r * 0.4 + 2, cy - r * 0.3 + 2, fill=BG, width=0, tags=tag)
            else:
                outer, inner = (r * 1.25, r * 0.8) if kind == "hazard" else (r * 1.3, r * 0.6) if kind == "bonus" else (r * 1.15, r * 0.5)
                c.create_polygon(star(cx, cy, outer, inner, 6 if kind == "hazard" else 5), fill=colour, outline=BG, width=2, tags=tag)
        elif STYLE == "blueprint":
            if kind == "player":
                c.create_rectangle(cx - r, cy - r, cx + r, cy + r, outline=colour, width=2, tags=tag)
                c.create_rectangle(cx - r / 2, cy - r / 2, cx + r / 2, cy + r / 2, outline=colour, tags=tag)
            elif kind == "hazard":
                c.create_oval(cx - r, cy - r, cx + r, cy + r, outline=colour, width=2, tags=tag)
                c.create_line(cx - r, cy - r, cx + r, cy + r, fill=colour, width=2, tags=tag)
                c.create_line(cx + r, cy - r, cx - r, cy + r, fill=colour, width=2, tags=tag)
            elif kind == "bonus":
                c.create_oval(cx - r, cy - r, cx + r, cy + r, outline=colour, width=2, tags=tag)
                c.create_oval(cx - r * 0.4, cy - r * 0.4, cx + r * 0.4, cy + r * 0.4, outline=colour, tags=tag)
            else:
                c.create_polygon(cx, cy - r, cx + r, cy, cx, cy + r, cx - r, cy, outline=colour, fill="", width=2, tags=tag)
        else:
            if kind == "player":
                c.create_rectangle(cx - r - 2, cy - r - 2, cx + r + 2, cy + r + 2, outline=colour, width=2, tags=tag)
                c.create_rectangle(cx - r, cy - r, cx + r, cy + r, fill=colour, width=0, tags=tag)
            elif kind == "hazard":
                c.create_line(cx - r, cy - r, cx + r, cy + r, fill=colour, width=3, tags=tag)
                c.create_line(cx + r, cy - r, cx - r, cy + r, fill=colour, width=3, tags=tag)
            elif kind == "bonus":
                c.create_oval(cx - r, cy - r, cx + r, cy + r, fill=colour, width=0, tags=tag)
            else:
                c.create_polygon(cx, cy - r, cx + r, cy, cx, cy + r, cx - r, cy, fill=colour, width=0, tags=tag)

    def draw(self):
        """Redraw the moving parts and the score line."""
        g = self.game
        self.draw_static()
        self.canvas.delete("dynamic")
        if g.goal:
            self.shape("goal", *g.goal)
        for target in g.targets:
            self.shape("target", *target)
        for item in g.bonus:
            self.shape("bonus", *item)
        scared = rules.TIMER_LABEL == "Power" and g.timer > 0
        for hazard in g.hazards:
            self.shape("hazard", hazard.x, hazard.y, TEXT if scared else None)
        self.shape("player", g.px, g.py)
        if g.score > self.best:
            self.best = g.score
        parts = [f"Score {g.score}", f"{rules.LEVEL_NAME} {g.wave}"]
        if not rules.REALTIME:
            parts.append(f"Turn {g.turn}/{rules.TURN_LIMIT}")
        if g.max_lives > 1:
            parts.append("Lives " + "\u2665" * g.lives)
        if rules.TIMER_LABEL:
            parts.append(f"{rules.TIMER_LABEL} {max(g.timer, 0)}")
        parts.append(f"Best {self.best}")
        self.hud.set("    ".join(parts))

    def overlay(self, title, message):
        """Show a message panel over the field."""
        self.canvas.delete("overlay")
        w, h = rules.WIDTH * CELL, rules.HEIGHT * CELL
        self.canvas.create_rectangle(w * 0.08, h * 0.2, w * 0.92, h * 0.8, fill=BG, outline=ACCENT, width=2, tags="overlay")
        self.canvas.create_text(w / 2, h * 0.36, text=title, fill=ACCENT, font=(FONT_FAMILY, 22, "bold"), tags="overlay")
        self.canvas.create_text(w / 2, h * 0.58, text=message, fill=TEXT, font=(FONT_FAMILY, 11), justify="center", width=w * 0.8, tags="overlay")

    # -- flow ---------------------------------------------------------------------------

    def begin(self):
        """Start a game, or continue a paused one."""
        if self.mode == "paused":
            self.toggle_pause()
            return
        if self.mode == "over":
            self.new_game()
        self.mode = "playing"
        self.down.clear()
        self.tapped = None
        self.canvas.delete("overlay")
        self.sound.start_music()
        self.schedule()

    def new_game(self):
        self.seed += 1
        self.game = rules.Game(self.seed)
        self.sound.seed = self.seed
        self.sound.reset()
        self.draw()

    def restart(self):
        """Throw away the current game and start another one."""
        self.sound.stop_music()
        self.mode = "over"
        self.begin()

    def toggle_pause(self):
        if self.mode == "playing":
            self.mode = "paused"
            self.sound.stop_music()
            self.down.clear()
            self.overlay("Paused", "Press Space to continue.")
        elif self.mode == "paused":
            self.canvas.delete("overlay")
            self.mode = "playing"
            self.sound.start_music()
            self.schedule()

    def toggle_sound(self):
        self.sound.enabled = not self.sound.enabled
        self.mute_button.configure(text="Sound: on" if self.sound.enabled else "Sound: off")
        if not self.sound.enabled:
            self.sound.stop_music()
        elif self.mode == "playing":
            self.sound.start_music()

    def schedule(self):
        """Arrange the next automatic tick; the interval shrinks as the levels go by."""
        if self.after_id is not None:
            self.root.after_cancel(self.after_id)
        self.after_id = self.root.after(self.game.tick_ms(), self.tick)

    def tick(self):
        self.after_id = None
        if self.mode != "playing":
            return
        self.advance(self.current_input())

    def current_input(self):
        """The command for the next tick, from the keys that are held or were just tapped."""
        tapped, self.tapped = self.tapped, None
        if rules.JUMPING:
            sides = [k for k in self.down if k in ("left", "right")]
            side = sides[-1] if sides else (tapped if tapped in ("left", "right") else None)
            if "up" in self.down or tapped == "up":
                return "up" + side if side else "up"
            return side or "wait"
        if self.down:
            return self.down[-1]
        return tapped or "wait"

    def advance(self, command):
        """Play one turn, update the screen and play the matching sound."""
        g = self.game
        g.step(command)
        self.draw()
        if g.status != rules.RUNNING:
            self.mode = "over"
            self.sound.stop_music()
            save_best(self.best)
            self.sound.play("win" if g.status == rules.WON else "lose")
            self.overlay("You win!" if g.status == rules.WON else "Game over", f"Score {g.score} (best {self.best}).\nPress Enter to play again.")
            return
        if g.event != "move" or not rules.REALTIME:
            self.sound.play(g.event)
        self.schedule()

    # -- keyboard -----------------------------------------------------------------------

    def on_press(self, event):
        key = event.keysym
        timer = self.releasing.pop(key, None)
        if timer is not None:
            self.root.after_cancel(timer)       # the system's key repeat: the key is still down
            return
        if key in self.keys_down:
            return                              # repeat without a release in between
        self.keys_down.add(key)
        if key == "space":
            if self.mode in ("ready", "over"):
                self.begin()
            else:
                self.toggle_pause()
        elif key == "Return":
            if self.mode in ("ready", "over"):
                self.begin()
        elif key in ("m", "M"):
            self.toggle_sound()
        elif key in KEYS and self.mode == "playing":
            direction = KEYS[key]
            self.down.append(direction)
            self.tapped = direction
            if not rules.REALTIME:
                self.advance(direction)         # turn based: move at once, then keep the rhythm

    def on_release(self, event):
        key = event.keysym
        # Some systems send a release before every repeat; wait a moment to see whether it repeats.
        self.releasing[key] = self.root.after(RELEASE_DELAY_MS, lambda: self._release(key))

    def _release(self, key):
        self.releasing.pop(key, None)
        self.keys_down.discard(key)
        direction = KEYS.get(key)
        if direction in self.down:
            self.down.remove(direction)

    def on_focus_out(self, event):
        self.down.clear()
        self.keys_down.clear()
        if event.widget is self.root and self.mode == "playing" and rules.REALTIME:
            self.toggle_pause()

    def close(self):
        """Stop the sound and close the window."""
        save_best(self.best)
        self.sound.close()
        if self.after_id is not None:
            self.root.after_cancel(self.after_id)
        self.root.destroy()


def run(seed, sound=True):
    """Open the window and play until it is closed."""
    root = tk.Tk()
    GameWindow(root, seed, sound)
    root.mainloop()
