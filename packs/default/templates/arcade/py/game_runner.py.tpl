"""Rules of @@title@@, a dodging game.

Movement is "@@slot.movement.name@@" (@@slot.movement.desc@@), the hazards are
"@@slot.hazard.name@@" (@@slot.hazard.desc@@) and the rules follow
"@@slot.rules.name@@" (@@slot.rules.desc@@). The longer you last, the faster and
busier it gets.
"""

from .base import (
    DIRECTIONS, DOWN, LEFT, LOST, RIGHT, RUNNING, UP, WAIT, WON,
    BaseGame, Hazard, clamp, roll, sign,
)

WIDTH = @@param.width@@
HEIGHT = @@param.height@@
TURN_LIMIT = @@param.turn_limit@@
TICK_MS = @@param.tick_ms@@
LEVEL_NAME = "Level"
REALTIME = True
JUMPING = False
DEFAULT_SEED = @@seed@@
HAZARD_BASE = @@param.hazards@@
COIN_BASE = @@param.targets@@
SAFE, SEEN, STREAK = 0, 1, 2


@@> movement@@


@@> hazard@@


@@> rules@@


def start_cell():
    return (snap_x(WIDTH // 2), HEIGHT - 1)


def respawn(game):
    game.px, game.py = start_cell()
    game.vx = game.vy = 0
    game.aux[SAFE] = 10


def lose_life(game):
    game.lives = max(game.lives - 1, 0)
    game.event = "hit"
    game.aux[STREAK] = 0
    if game.lives == 0:
        game.status = LOST
    else:
        respawn(game)


def random_cell(game, min_y, max_y):
    """A random cell between rows `min_y` and `max_y` in a column the player can use."""
    return (snap_x(roll(game.rng, 0, WIDTH - 1)), roll(game.rng, min_y, max_y))


def take_coins(game, points):
    game.score += game.collect_targets() * points


def top_up_coins(game):
    """Keep a few coins on the field."""
    while len(game.targets) < COIN_BASE:
        cell = random_cell(game, 1, max(HEIGHT - 3, 1))
        if cell not in game.targets:
            game.targets.append(cell)


def resolve_contacts(game):
    """Lose a life when a hazard shares the player's cell."""
    if game.hazard_hit() and game.aux[SAFE] == 0:
        lose_life(game)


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
        respawn(self)
        seed_hazards(self)
        top_up_coins(self)
        self.aux[SEEN] = 1

    def step(self, command):
        """Play one tick. Does nothing once the game is over."""
        if self.status != RUNNING:
            return
        before = self.score
        self.event = "move"
        self.turn += 1
        move_player(self, command)
        resolve_contacts(self)
        if self.status == RUNNING:
            advance_hazards(self)
            resolve_contacts(self)
        if self.status == RUNNING:
            evaluate_rules(self)
        if self.aux[SEEN] != self.wave:
            self.aux[SEEN] = self.wave
            add_hazard(self)
        self.aux[SAFE] = max(self.aux[SAFE] - 1, 0)
        if self.status == RUNNING and self.turn >= TURN_LIMIT:
            self.status = WON
        self.settle(before)

    def auto_input(self):
        """A simple computer player: try each move and keep the first one that is safe."""
        order = [UP] if PUSH_UP else []
        if self.targets:
            tx, ty = min(self.targets, key=lambda t: abs(t[0] - self.px) + abs(t[1] - self.py))
            if tx < self.px:
                order.append(LEFT)
            elif tx > self.px:
                order.append(RIGHT)
            if ty < self.py:
                order.append(UP)
            elif ty > self.py:
                order.append(DOWN)
        order += [WAIT, LEFT, RIGHT, UP, DOWN]
        for command in order:
            trial = self.clone()
            trial.step(command)
            if trial.status == RUNNING and trial.lives >= self.lives:
                return command
        return WAIT
