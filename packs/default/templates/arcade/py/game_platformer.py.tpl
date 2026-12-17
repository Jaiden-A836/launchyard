"""Rules of @@title@@, a platformer.

Movement is "@@slot.movement.name@@" (@@slot.movement.desc@@), the enemies are
"@@slot.hazard.name@@" (@@slot.hazard.desc@@) and the rules follow
"@@slot.rules.name@@" (@@slot.rules.desc@@). Every level is built from the seed
and gets harder: more pits, more enemies and a faster game.
"""

from .base import (
    DIRECTIONS, LEFT, LOST, RIGHT, RUNNING, UP, UPLEFT, UPRIGHT, WAIT, WON,
    BaseGame, Hazard, clamp, roll,
)

WIDTH = @@param.width@@
HEIGHT = @@param.height@@
TURN_LIMIT = @@param.turn_limit@@
TICK_MS = @@param.tick_ms@@
LEVEL_NAME = "Level"
REALTIME = True
JUMPING = True
DEFAULT_SEED = @@seed@@
ENEMY_BASE = @@param.hazards@@
COIN_COUNT = @@param.targets@@
STOMP_SCORE = 50
AIR, JUMPS_USED, JUMP_HELD, SAFE = 0, 1, 2, 3


@@> movement@@


@@> hazard@@


@@> rules@@


def goal_cell():
    return (WIDTH - 2, HEIGHT - 2)


def respawn(game):
    game.px, game.py = 1, HEIGHT - 2
    game.vx = game.vy = 0
    game.aux[AIR] = 0
    game.aux[JUMPS_USED] = 0
    game.aux[SAFE] = 10


def lose_life(game):
    game.lives = max(game.lives - 1, 0)
    game.event = "hit"
    if game.lives == 0:
        game.status = LOST
    else:
        respawn(game)


def next_level(game):
    game.wave += 1
    build_level(game)
    respawn(game)
    game.event = "level"


def take_coins(game, points):
    game.score += game.collect_targets() * points


def jump_profile():
    """Height in cells and ticks in the air of one jump from level ground."""
    vy, y, ticks, rise = -JUMP_SPEED, 0, 0, 0
    while True:
        ticks += 1
        if ticks % GRAVITY_PERIOD == 0:
            vy = min(vy + 1, MAX_FALL)
        y += vy
        rise = max(rise, -y)
        if y >= 0:
            return rise, ticks


def standing_cells(game):
    """Cells where something can stand: free, with a wall below, away from the start and the flag."""
    cells = []
    for x, y in sorted(game.walls):
        if y - 1 >= 0 and 6 <= x <= WIDTH - 5 and (x, y - 1) not in game.walls:
            cells.append((x, y - 1))
    return cells


def build_level(game):
    """Build the floor, the platforms, the coins, the flag and the enemies of the current level."""
    level = game.wave
    rise, air = jump_profile()
    reach = rise * (AIR_JUMPS + 1) - AIR_JUMPS
    floor = HEIGHT - 1
    game.walls = set()
    game.targets = []
    game.hazards = []
    game.bonus = []
    game.goal = goal_cell()
    widest = max(min(clamp(air - 2, 2, 4), 2 + level // 3), 2)
    pits = []
    for _ in range(min(1 + level // 2, 5)):
        width = roll(game.rng, 2, widest)
        start = roll(game.rng, 7, WIDTH - 8 - width)
        if all(start + width + 3 <= s or s + w + 3 <= start for s, w in pits):
            pits.append((start, width))
    for x in range(WIDTH):
        if not any(s <= x < s + w for s, w in pits):
            game.walls.add((x, floor))
    coins = []
    for _ in range(min(3 + level // 2, 8)):
        length = roll(game.rng, 3, 5)
        x = roll(game.rng, 2, WIDTH - 4 - length)
        height = roll(game.rng, max(min(rise, reach), 2), max(min(reach, floor - 2), 2))
        y = floor - height
        for dx in range(length):
            game.walls.add((x + dx, y))
        coins.append((x + length // 2, y - 1))
    while len(coins) < COIN_COUNT:
        x = roll(game.rng, 3, WIDTH - 4)
        if (x, floor) in game.walls and (x, floor - 1) not in coins:
            coins.append((x, floor - 1))
    game.targets = coins
    spawn_enemies(game, min(ENEMY_BASE + level // 2, 7))
    level_ready(game)


def move_player(game, command):
    """Move left or right, jump, and fall."""
    dx = DIRECTIONS.get(command, (0, 0))[0]
    wants_jump = command in (UP, UPLEFT, UPRIGHT)
    grounded = (game.px, game.py + 1) in game.walls
    if wants_jump and game.aux[JUMP_HELD] == 0:
        if grounded:
            game.vy = -JUMP_SPEED
            game.aux[AIR] = 0
            game.event = "jump"
        elif game.aux[JUMPS_USED] < AIR_JUMPS:
            game.aux[JUMPS_USED] += 1
            game.vy = -JUMP_SPEED
            game.aux[AIR] = 0
            game.event = "jump"
    game.aux[JUMP_HELD] = 1 if wants_jump else 0
    if dx and not game.is_wall(game.px + dx, game.py):
        game.px += dx
    game.aux[AIR] += 1
    if game.aux[AIR] % GRAVITY_PERIOD == 0:
        game.vy = min(game.vy + 1, MAX_FALL)
    step = 1 if game.vy > 0 else -1 if game.vy < 0 else 0
    for _ in range(abs(game.vy)):
        below = game.py + step
        if below >= HEIGHT:
            lose_life(game)
            return
        if below < 0 or (game.px, below) in game.walls:
            game.vy = 0
            break
        game.py = below
    if (game.px, game.py + 1) in game.walls:
        game.vy = 0
        game.aux[AIR] = 0
        game.aux[JUMPS_USED] = 0


def resolve_contacts(game, came_from):
    """Stomp enemies that were landed on, and take a life from any other touch."""
    falling = game.vy > 0
    stomped, hurt = [], False
    for index, hazard in enumerate(game.hazards):
        if (hazard.x, hazard.y) != (game.px, game.py):
            continue
        if hazard.state == 1 and falling and came_from < hazard.y:
            stomped.append(index)
        else:
            hurt = True
    for index in reversed(stomped):
        del game.hazards[index]
        game.score += STOMP_SCORE
        game.vy = -2
        game.aux[AIR] = 0
    if hurt and game.aux[SAFE] == 0:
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
        build_level(self)
        respawn(self)

    def step(self, command):
        """Play one tick. Does nothing once the game is over."""
        if self.status != RUNNING:
            return
        before = self.score
        self.event = "move"
        self.turn += 1
        came_from = self.py
        move_player(self, command)
        if self.status == RUNNING:
            advance_hazards(self)
            resolve_contacts(self, came_from)
        if self.status == RUNNING:
            evaluate_rules(self)
        self.aux[SAFE] = max(self.aux[SAFE] - 1, 0)
        if self.status == RUNNING and self.turn >= TURN_LIMIT:
            self.status = WON
        self.settle(before)

    def auto_input(self):
        """A simple computer player: run to the flag, jump over pits and enemies."""
        if self.goal:
            aim_x = self.goal[0]
        elif self.targets:
            aim_x = min(self.targets, key=lambda t: abs(t[0] - self.px))[0]
        else:
            aim_x = WIDTH - 2
        right = aim_x >= self.px
        run, leap = (RIGHT, UPRIGHT) if right else (LEFT, UPLEFT)
        step = 1 if right else -1
        pit = any((self.px + step * n, self.py + 1) not in self.walls for n in (1, 2))
        blocked = (self.px + step, self.py) in self.walls
        enemy = any(
            abs(h.y - self.py) <= 1 and any(h.x == self.px + step * n for n in (1, 2, 3))
            for h in self.hazards
        )
        order = [leap, run, UP, WAIT] if (pit or blocked or enemy) else [run, leap, UP, WAIT]
        for command in order:
            trial = self.clone()
            trial.step(command)
            if trial.status == RUNNING and trial.lives >= self.lives:
                return command
        return order[0]
