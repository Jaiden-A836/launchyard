"""Rules of @@title@@, a maze chase.

Movement is "@@slot.movement.name@@" (@@slot.movement.desc@@), the ghosts are
"@@slot.hazard.name@@" (@@slot.hazard.desc@@) and the rules follow
"@@slot.rules.name@@" (@@slot.rules.desc@@). Every level is a new maze built from
the seed, with more and faster ghosts.
"""

from collections import deque

from .base import (
    DIRECTIONS, DOWN, LEFT, LOST, RIGHT, RUNNING, UP, WAIT, WON,
    BaseGame, Hazard, clamp, roll,
)

WIDTH = @@param.width@@ | 1
HEIGHT = @@param.height@@ | 1
TURN_LIMIT = @@param.turn_limit@@
TICK_MS = @@param.tick_ms@@
LEVEL_NAME = "Level"
REALTIME = True
JUMPING = False
DEFAULT_SEED = @@seed@@
GHOST_BASE = @@param.hazards@@
DOT_SCORE = 10
GHOST_SCORE = 200
DESIRED_X, DESIRED_Y, SAFE = 0, 1, 2
DIRS = ((0, -1), (0, 1), (-1, 0), (1, 0))


@@> movement@@


@@> hazard@@


@@> rules@@


def distance(a, b):
    return abs(a[0] - b[0]) + abs(a[1] - b[1])


def frightened(game):
    return game.timer > 0 and TIMER_LABEL == "Power"


def neighbor(game, pos, direction):
    """The cell next to `pos` in `direction`, or None when a wall is in the way."""
    x, y = pos[0] + direction[0], pos[1] + direction[1]
    if WRAP:
        x %= WIDTH
    return None if game.is_wall(x, y) else (x, y)


def player_start():
    return ((WIDTH // 2) | 1, HEIGHT - 2)


def homes():
    """Where ghosts start, in the middle of the maze."""
    cx, cy = (WIDTH // 2) | 1, (HEIGHT // 2) | 1
    return [(cx + dx, cy + dy) for dx, dy in ((0, 0), (-2, 0), (2, 0), (0, -2), (0, 2))]


def respawn(game):
    game.px, game.py = player_start()
    game.vx = game.vy = 0
    game.aux[DESIRED_X] = game.aux[DESIRED_Y] = 0
    game.aux[SAFE] = 12
    places = homes()
    for index, ghost in enumerate(game.hazards):
        ghost.x, ghost.y = places[index % len(places)]
        ghost.dx = ghost.dy = 0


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


def random_open_cell(game):
    """A random open cell that is not under the player."""
    for _ in range(80):
        cell = (roll(game.rng, 1, WIDTH - 2), roll(game.rng, 1, HEIGHT - 2))
        if not game.is_wall(*cell) and cell != (game.px, game.py):
            return cell
    return None


def build_level(game):
    """Carve a new maze, put dots in every corridor and place the ghosts."""
    w, h = WIDTH, HEIGHT
    opened = {(1, 1)}
    stack = [(1, 1)]
    while stack:
        x, y = stack[-1]
        options = [
            (dx, dy) for dx, dy in DIRS
            if 0 < x + dx * 2 < w - 1 and 0 < y + dy * 2 < h - 1 and (x + dx * 2, y + dy * 2) not in opened
        ]
        if not options:
            stack.pop()
            continue
        dx, dy = options[roll(game.rng, 0, len(options) - 1)]
        opened.add((x + dx, y + dy))
        opened.add((x + dx * 2, y + dy * 2))
        stack.append((x + dx * 2, y + dy * 2))
    for y in range(1, h - 1):
        for x in range(1, w - 1):
            if (x + y) % 2 == 1 and (x, y) not in opened and game.rng.random() < 0.3:
                opened.add((x, y))
    if WRAP:
        middle = (h // 2) | 1
        opened.add((0, middle))
        opened.add((w - 1, middle))
    start = player_start()
    game.walls = {(x, y) for y in range(h) for x in range(w) if (x, y) not in opened}
    game.targets = [(x, y) for y in range(h) for x in range(w) if (x, y) in opened and (x, y) != start]
    game.bonus = []
    game.goal = None
    places = homes()
    game.hazards = [
        Hazard(places[slot % len(places)][0], places[slot % len(places)][1])
        for slot in range(min(GHOST_BASE + game.wave // 2, 5))
    ]
    level_ready(game)


def resolve_contacts(game):
    """Take a life from any ghost touching the player, or eat ghosts while they are frightened."""
    scared = frightened(game)
    places = homes()
    hurt = False
    for index, ghost in enumerate(game.hazards):
        if (ghost.x, ghost.y) != (game.px, game.py):
            continue
        if scared:
            ghost.x, ghost.y = places[index % len(places)]
            game.score += GHOST_SCORE
        else:
            hurt = True
    if hurt and game.aux[SAFE] == 0:
        lose_life(game)


def flee(game, origin, options):
    return max(options, key=lambda d: distance(neighbor(game, origin, d) or origin, (game.px, game.py)))


def advance_hazards(game):
    """Move every ghost one cell. Frightened ghosts run away at half speed; at first
    ghosts also rest every fourth tick."""
    scared = frightened(game)
    for index, ghost in enumerate(game.hazards):
        if scared:
            if not game.every(2):
                continue
        elif game.wave < 3 and game.tick_on(4, index):
            continue
        origin = (ghost.x, ghost.y)
        options = [d for d in DIRS if neighbor(game, origin, d) is not None]
        if not options:
            continue
        forward = [d for d in options if d != (-ghost.dx, -ghost.dy)]
        pool = forward or options
        direction = flee(game, origin, pool) if scared else choose_direction(game, ghost, index, pool)
        nxt = neighbor(game, origin, direction)
        if nxt is not None:
            ghost.x, ghost.y = nxt
            ghost.dx, ghost.dy = direction


def first_step(game, goals, blocked):
    """Breadth-first search to the nearest goal; returns the first step of the path."""
    goals = set(goals)
    start = (game.px, game.py)
    seen = {start}
    queue = deque()
    for direction in DIRS:
        nxt = neighbor(game, start, direction)
        if nxt is not None and nxt not in seen and not blocked(nxt):
            seen.add(nxt)
            queue.append((nxt, direction))
    while queue:
        pos, first = queue.popleft()
        if pos in goals:
            return first
        for direction in DIRS:
            nxt = neighbor(game, pos, direction)
            if nxt is not None and nxt not in seen and not blocked(nxt):
                seen.add(nxt)
                queue.append((nxt, first))
    return None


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
        move_player(self, command)
        self.score += self.collect_targets() * DOT_SCORE
        resolve_contacts(self)
        if self.status == RUNNING:
            advance_hazards(self)
            resolve_contacts(self)
        if self.status == RUNNING:
            evaluate_rules(self)
        self.timer = max(self.timer - 1, 0)
        self.aux[SAFE] = max(self.aux[SAFE] - 1, 0)
        if self.status == RUNNING and self.turn >= TURN_LIMIT:
            self.status = WON
        self.settle(before)

    def auto_input(self):
        """A simple computer player: walk to the nearest dot and keep away from ghosts."""
        goals = self.bonus if not self.targets else self.targets
        scared = frightened(self)

        def near_ghost(cell):
            return not scared and any(distance((g.x, g.y), cell) <= 1 for g in self.hazards)

        for avoid in (True, False):
            direction = first_step(self, goals, lambda cell, avoid=avoid: avoid and near_ghost(cell))
            if direction is not None:
                return {(0, -1): UP, (0, 1): DOWN, (-1, 0): LEFT}.get(direction, RIGHT)
        return WAIT
