"""Shared pieces of every arcade game: commands, helpers and the state of a game."""

import random

UP, DOWN, LEFT, RIGHT, WAIT = "up", "down", "left", "right", "wait"
UPLEFT, UPRIGHT = "upleft", "upright"
COMMANDS = (UP, DOWN, LEFT, RIGHT, UPLEFT, UPRIGHT, WAIT)
DIRECTIONS = {
    UP: (0, -1), DOWN: (0, 1), LEFT: (-1, 0), RIGHT: (1, 0),
    UPLEFT: (-1, -1), UPRIGHT: (1, -1), WAIT: (0, 0),
}
RUNNING, WON, LOST = "running", "won", "lost"


def clamp(value, low, high):
    """Keep `value` between `low` and `high`."""
    return max(low, min(high, value))


def sign(value):
    """-1, 0 or 1 depending on the sign of `value`."""
    return (value > 0) - (value < 0)


def roll(rng, low, high):
    """A random whole number from `low` to `high`, both included."""
    return rng.randint(low, high)


def ramp_tick(base, level):
    """Interval between ticks at `level`: every level is a little faster, up to twice as fast."""
    return int(base * max(0.94 ** max(level - 1, 0), 0.5))


class Hazard:
    """A moving obstacle with a cell, a speed in cells per turn and a free `state` value."""

    def __init__(self, x, y, dx=0, dy=0, state=0):
        self.x, self.y, self.dx, self.dy, self.state = x, y, dx, dy, state


class BaseGame:
    """The state every arcade game has. Each game adds its own rules."""

    LEVEL_NAME = "Level"
    REALTIME = False
    JUMPING = False
    TIMER_LABEL = ""
    TURN_LIMIT = 0
    TICK_MS = 100

    def __init__(self, seed, width, height, lives):
        self.seed = seed
        self.rng = random.Random(seed)
        self.width, self.height = width, height
        self.px = self.py = 0
        self.vx = self.vy = 0
        self.hazards = []
        self.targets = []
        self.bonus = []
        self.walls = set()
        self.goal = None
        self.score = 0
        self.turn = 0
        self.wave = 1
        self.lives = self.max_lives = lives
        self.timer = 0
        self.aux = [0, 0, 0, 0]
        self.status = RUNNING
        self.event = "start"

    def clone(self):
        """A copy that can be played forward without changing this game."""
        other = object.__new__(type(self))
        other.__dict__.update(self.__dict__)
        other.hazards = [Hazard(h.x, h.y, h.dx, h.dy, h.state) for h in self.hazards]
        other.targets = list(self.targets)
        other.bonus = list(self.bonus)
        other.aux = list(self.aux)
        other.rng = random.Random()
        other.rng.setstate(self.rng.getstate())
        return other

    def tick_ms(self):
        """Milliseconds until the next tick; later levels are faster."""
        return ramp_tick(self.TICK_MS, self.wave)

    def in_field(self, x, y):
        """Whether a cell is inside the field."""
        return 0 <= x < self.width and 0 <= y < self.height

    def is_wall(self, x, y):
        """Whether a cell is solid. Cells outside the field count as solid."""
        return not self.in_field(x, y) or (x, y) in self.walls

    def hazard_hit(self):
        """Whether any hazard shares the player's cell."""
        return any((h.x, h.y) == (self.px, self.py) for h in self.hazards)

    def collect_targets(self):
        """Remove targets on the player's cell and return how many were taken."""
        before = len(self.targets)
        self.targets = [t for t in self.targets if t != (self.px, self.py)]
        return before - len(self.targets)

    def collect_bonus(self):
        """Remove bonus items on the player's cell and return how many were taken."""
        before = len(self.bonus)
        self.bonus = [b for b in self.bonus if b != (self.px, self.py)]
        return before - len(self.bonus)

    def every(self, n):
        """Whether the current turn is a multiple of `n`."""
        return n != 0 and self.turn % n == 0

    def tick_on(self, n, offset):
        """Whether `turn + offset` is a multiple of `n`."""
        return n != 0 and (self.turn + offset) % n == 0

    def settle(self, score_before):
        """Decide what to tell the window about the turn that just ended."""
        if self.status == WON:
            self.event = "win"
        elif self.status == LOST:
            self.event = "lose"
        elif self.score < score_before or self.event == "hit":
            self.event = "hit"
        elif self.event == "level":
            self.event = "level"
        elif self.score > score_before:
            self.event = "collect"
        elif self.event == "jump":
            self.event = "jump"
        else:
            self.event = "move"

    def summary(self):
        """One line describing the current state."""
        return (
            f"status={self.status} score={self.score} turn={self.turn}/{self.TURN_LIMIT} "
            f"wave={self.wave} lives={self.lives}"
        )
