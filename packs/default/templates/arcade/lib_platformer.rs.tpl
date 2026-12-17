//! @@title@@ is a small platformer that plays in a window, with synthesized sound.
//!
//! Movement is "@@slot.movement.name@@" (@@slot.movement.desc@@), the enemies are
//! "@@slot.hazard.name@@" (@@slot.hazard.desc@@) and the rules follow
//! "@@slot.rules.name@@" (@@slot.rules.desc@@). Every level is built from the seed
//! and gets harder: more pits, more enemies, and a faster game.

@@platform.rust_guard@@

pub mod app;
pub mod audio;
pub mod base;
pub mod gui;
pub mod rng;

pub use base::{Game, Hazard, Input, Pos, Status};
use base::{ramp_tick, roll};

/// Playfield width in cells.
pub const WIDTH: i32 = @@param.width@@;
/// Playfield height in cells.
pub const HEIGHT: i32 = @@param.height@@;
/// Tick after which a game always ends as a win.
pub const TURN_LIMIT: u32 = @@param.turn_limit@@;
/// Milliseconds between ticks on the first level.
pub const TICK_MS: u32 = @@param.tick_ms@@;
/// Name of the counter that grows as the game goes on.
pub const LEVEL_NAME: &str = "Level";
/// Whether the game runs on its own clock (otherwise it waits for each move).
pub const REALTIME: bool = true;
/// Whether Up jumps, which lets the window send Up together with Left or Right.
pub const JUMPING: bool = true;
/// Seed used when none is given on the command line.
pub const DEFAULT_SEED: u64 = @@seed@@;

const ENEMY_BASE: usize = @@param.hazards@@;
const COIN_COUNT: usize = @@param.targets@@;
const STOMP_SCORE: u32 = 50;
const AIR: usize = 0;
const JUMPS_USED: usize = 1;
const JUMP_HELD: usize = 2;
const SAFE: usize = 3;

@@> movement@@

@@> hazard@@

@@> rules@@

impl Game {
    /// Start a new game on the first level.
    pub fn new(seed: u64) -> Self {
        let mut game = Self::empty(seed);
        build_level(&mut game);
        respawn(&mut game);
        game
    }

    /// Milliseconds until the next tick; later levels are faster.
    pub fn tick_ms(&self) -> u32 {
        ramp_tick(TICK_MS, self.wave)
    }

    /// Play one tick. Does nothing once the game is over.
    pub fn step(&mut self, input: Input) {
        if self.status != Status::Running {
            return;
        }
        let before = self.score;
        self.event = "move";
        self.turn += 1;
        let came_from = self.player.y;
        move_player(self, input);
        if self.status == Status::Running {
            advance_hazards(self);
            resolve_contacts(self, came_from);
        }
        if self.status == Status::Running {
            evaluate_rules(self);
        }
        self.aux[SAFE] = (self.aux[SAFE] - 1).max(0);
        if self.status == Status::Running && self.turn >= TURN_LIMIT {
            self.status = Status::Won;
        }
        self.settle(before);
    }

    /// A simple computer player: run to the flag, jump over pits and enemies.
    pub fn auto_input(&self) -> Input {
        let aim = self
            .goal
            .or_else(|| {
                self.targets
                    .iter()
                    .copied()
                    .min_by_key(|t| (t.x - self.player.x).abs())
            })
            .unwrap_or(Pos { x: WIDTH - 2, y: 0 });
        let right = aim.x >= self.player.x;
        let (run, leap) = if right {
            (Input::Right, Input::UpRight)
        } else {
            (Input::Left, Input::UpLeft)
        };
        let step = if right { 1 } else { -1 };
        let ahead = |n: i32| Pos {
            x: self.player.x + step * n,
            y: self.player.y,
        };
        let pit = (1..=2).any(|n| !self.walls.contains(&Pos { x: ahead(n).x, y: self.player.y + 1 }));
        let blocked = self.walls.contains(&ahead(1));
        let enemy = self
            .hazards
            .iter()
            .any(|h| (h.pos.y - self.player.y).abs() <= 1 && (1..=3).any(|n| h.pos.x == ahead(n).x));
        let order = if pit || blocked || enemy {
            [leap, run, Input::Up, Input::Wait]
        } else {
            [run, leap, Input::Up, Input::Wait]
        };
        for input in order {
            let mut trial = self.clone();
            trial.step(input);
            if trial.status == Status::Running && trial.lives >= self.lives {
                return input;
            }
        }
        order[0]
    }
}

fn goal_cell() -> Pos {
    Pos {
        x: WIDTH - 2,
        y: HEIGHT - 2,
    }
}

fn respawn(game: &mut Game) {
    game.player = Pos { x: 1, y: HEIGHT - 2 };
    game.velocity = (0, 0);
    game.aux[AIR] = 0;
    game.aux[JUMPS_USED] = 0;
    game.aux[SAFE] = 10;
}

fn lose_life(game: &mut Game) {
    game.lives = game.lives.saturating_sub(1);
    game.event = "hit";
    if game.lives == 0 {
        game.status = Status::Lost;
    } else {
        respawn(game);
    }
}

fn next_level(game: &mut Game) {
    game.wave += 1;
    build_level(game);
    respawn(game);
    game.event = "level";
}

fn take_coins(game: &mut Game, points: u32) {
    let taken = game.collect_targets();
    game.score += taken as u32 * points;
}

/// Height in cells and ticks in the air of one jump from level ground.
fn jump_profile() -> (i32, i32) {
    let (mut vy, mut y, mut ticks, mut rise) = (-JUMP_SPEED, 0i32, 0i32, 0i32);
    loop {
        ticks += 1;
        if ticks % GRAVITY_PERIOD == 0 {
            vy = (vy + 1).min(MAX_FALL);
        }
        y += vy;
        rise = rise.max(-y);
        if y >= 0 {
            return (rise, ticks);
        }
    }
}

/// Cells where something can stand: free, with a wall below, away from the start and the flag.
#[allow(dead_code)]
fn standing_cells(game: &Game) -> Vec<Pos> {
    game.walls
        .iter()
        .map(|wall| Pos { x: wall.x, y: wall.y - 1 })
        .filter(|cell| cell.y >= 0 && cell.x >= 6 && cell.x <= WIDTH - 5 && !game.walls.contains(cell))
        .collect()
}

/// Build the floor, the platforms, the coins, the flag and the enemies of the current level.
fn build_level(game: &mut Game) {
    let level = game.wave as i32;
    let (rise, air) = jump_profile();
    let reach = rise * (AIR_JUMPS + 1) - AIR_JUMPS;
    let floor = HEIGHT - 1;
    game.walls.clear();
    game.targets.clear();
    game.hazards.clear();
    game.bonus.clear();
    game.goal = Some(goal_cell());

    let widest = (air - 2).clamp(2, 4).min(2 + level / 3).max(2);
    let mut pits: Vec<(i32, i32)> = Vec::new();
    for _ in 0..(1 + level / 2).min(5) {
        let width = roll(&mut game.rng, 2, widest);
        let start = roll(&mut game.rng, 7, WIDTH - 8 - width);
        if pits
            .iter()
            .all(|(s, w)| start + width + 3 <= *s || *s + *w + 3 <= start)
        {
            pits.push((start, width));
        }
    }
    for x in 0..WIDTH {
        if !pits.iter().any(|(s, w)| x >= *s && x < *s + *w) {
            game.walls.push(Pos { x, y: floor });
        }
    }

    let mut coins = Vec::new();
    for _ in 0..(3 + level / 2).min(8) {
        let length = roll(&mut game.rng, 3, 5);
        let x = roll(&mut game.rng, 2, WIDTH - 4 - length);
        let height = roll(&mut game.rng, rise.min(reach).max(2), reach.min(floor - 2).max(2));
        let y = floor - height;
        for dx in 0..length {
            game.walls.push(Pos { x: x + dx, y });
        }
        coins.push(Pos { x: x + length / 2, y: y - 1 });
    }
    while coins.len() < COIN_COUNT {
        let x = roll(&mut game.rng, 3, WIDTH - 4);
        let cell = Pos { x, y: floor - 1 };
        if game.walls.contains(&Pos { x, y: floor }) && !coins.contains(&cell) {
            coins.push(cell);
        }
    }
    game.targets = coins;

    let count = (ENEMY_BASE + (level / 2) as usize).min(7);
    spawn_enemies(game, count);
    level_ready(game);
}

/// Move left or right, jump, and fall.
fn move_player(game: &mut Game, input: Input) {
    let (dx, _) = input.axis();
    let wants_jump = matches!(input, Input::Up | Input::UpLeft | Input::UpRight);
    let ground = Pos {
        x: game.player.x,
        y: game.player.y + 1,
    };
    let grounded = game.walls.contains(&ground);
    if wants_jump && game.aux[JUMP_HELD] == 0 {
        if grounded {
            game.velocity.1 = -JUMP_SPEED;
            game.aux[AIR] = 0;
            game.event = "jump";
        } else if game.aux[JUMPS_USED] < AIR_JUMPS {
            game.aux[JUMPS_USED] += 1;
            game.velocity.1 = -JUMP_SPEED;
            game.aux[AIR] = 0;
            game.event = "jump";
        }
    }
    game.aux[JUMP_HELD] = i32::from(wants_jump);

    let next = Pos {
        x: game.player.x + dx,
        y: game.player.y,
    };
    if dx != 0 && !game.is_wall(next) {
        game.player = next;
    }

    game.aux[AIR] += 1;
    if game.aux[AIR] % GRAVITY_PERIOD == 0 {
        game.velocity.1 = (game.velocity.1 + 1).min(MAX_FALL);
    }
    let step = game.velocity.1.signum();
    for _ in 0..game.velocity.1.abs() {
        let below = Pos {
            x: game.player.x,
            y: game.player.y + step,
        };
        if below.y >= HEIGHT {
            lose_life(game);
            return;
        }
        if below.y < 0 || game.walls.contains(&below) {
            game.velocity.1 = 0;
            break;
        }
        game.player = below;
    }
    let ground = Pos {
        x: game.player.x,
        y: game.player.y + 1,
    };
    if game.walls.contains(&ground) {
        game.velocity.1 = 0;
        game.aux[AIR] = 0;
        game.aux[JUMPS_USED] = 0;
    }
}

/// Stomp enemies that were landed on, and take a life from any other touch.
fn resolve_contacts(game: &mut Game, came_from: i32) {
    let player = game.player;
    let falling = game.velocity.1 > 0;
    let mut stomped = Vec::new();
    let mut hurt = false;
    for (index, hazard) in game.hazards.iter().enumerate() {
        if hazard.pos != player {
            continue;
        }
        if hazard.state == 1 && falling && came_from < hazard.pos.y {
            stomped.push(index);
        } else {
            hurt = true;
        }
    }
    for index in stomped.into_iter().rev() {
        game.hazards.remove(index);
        game.score += STOMP_SCORE;
        game.velocity.1 = -2;
        game.aux[AIR] = 0;
    }
    if hurt && game.aux[SAFE] == 0 {
        lose_life(game);
    }
}
