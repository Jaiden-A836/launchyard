"""Rules of @@title@@.

Movement is "@@slot.movement.name@@" (@@slot.movement.desc@@), the hazards are
"@@slot.hazard.name@@" (@@slot.hazard.desc@@) and the rules follow
"@@slot.rules.name@@" (@@slot.rules.desc@@). All randomness comes from a seeded
generator, so the same seed always plays out the same way.
"""

from .base import (
    DIRECTIONS, DOWN, LEFT, LOST, RIGHT, RUNNING, UP, WAIT, WON,
    BaseGame, Hazard, clamp, ramp_tick, roll, sign,
)

WIDTH = @@param.width@@
HEIGHT = @@param.height@@
TURN_LIMIT = @@param.turn_limit@@
TICK_MS = @@param.tick_ms@@
LEVEL_NAME = "Wave"
REALTIME = False
JUMPING = False
DEFAULT_SEED = @@seed@@
HAZARD_COUNT = @@param.hazards@@
TARGET_COUNT = @@param.targets@@


def random_cell(game, min_y, max_y):
    """A random cell between rows `min_y` and `max_y` that is not under the player."""
    cell = (0, min_y)
    for _ in range(16):
        cell = (snap_x(roll(game.rng, 0, WIDTH - 1)), roll(game.rng, min_y, max_y))
        if cell != (game.px, game.py):
            break
    return cell


@@> movement@@


@@> hazard@@


@@> rules@@


class Game(BaseGame):
    """The complete state of one game."""

    LEVEL_NAME = LEVEL_NAME
    REALTIME = REALTIME
    JUMPING = JUMPING
    TIMER_LABEL = TIMER_LABEL
    TURN_LIMIT = TURN_LIMIT
    TICK_MS = TICK_MS

    def __init__(self, seed=DEFAULT_SEED):
        super().__init__(seed, WIDTH, HEIGHT, MAX_LIVES)
        self.px, self.py = snap_x(WIDTH // 2), HEIGHT - 1
        for _ in range(HAZARD_COUNT):
            spawn_hazard(self)
        spawn_targets(self)

    def step(self, command):
        """Play one turn. Does nothing once the game is over."""
        if self.status != RUNNING:
            return
        before = self.score
        self.event = "move"
        self.turn += 1
        apply_movement(self, command)
        advance_hazards(self)
        evaluate_rules(self)
        self.settle(before)

    def auto_input(self):
        """A simple computer player: walk towards the nearest target."""
        if not self.targets:
            return WAIT
        tx, ty = min(self.targets, key=lambda t: abs(t[0] - self.px) + abs(t[1] - self.py))
        dx, dy = tx - self.px, ty - self.py
        if abs(dx) >= abs(dy) and dx:
            return RIGHT if dx > 0 else LEFT
        if dy:
            return DOWN if dy > 0 else UP
        return WAIT
