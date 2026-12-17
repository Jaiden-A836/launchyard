//! @@title@@ is a small dodging game that plays in a window, with synthesized sound.
//!
//! Movement is "@@slot.movement.name@@" (@@slot.movement.desc@@), the hazards are
//! "@@slot.hazard.name@@" (@@slot.hazard.desc@@) and the rules follow
//! "@@slot.rules.name@@" (@@slot.rules.desc@@). The longer you last, the faster and
//! busier it gets.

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
pub const JUMPING: bool = false;
/// Seed used when none is given on the command line.
pub const DEFAULT_SEED: u64 = @@seed@@;

#[allow(dead_code)]
const HAZARD_BASE: usize = @@param.hazards@@;
const COIN_BASE: usize = @@param.targets@@;
const SAFE: usize = 0;
const SEEN: usize = 1;
const STREAK: usize = 2;

@@> movement@@

@@> hazard@@

@@> rules@@

impl Game {
    /// Start a new game.
    pub fn new(seed: u64) -> Self {
        let mut game = Self::empty(seed);
        respawn(&mut game);
        seed_hazards(&mut game);
        top_up_coins(&mut game);
        game.aux[SEEN] = 1;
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
        move_player(self, input);
        resolve_contacts(self);
        if self.status == Status::Running {
            advance_hazards(self);
            resolve_contacts(self);
        }
        if self.status == Status::Running {
            evaluate_rules(self);
        }
        if self.aux[SEEN] != self.wave as i32 {
            self.aux[SEEN] = self.wave as i32;
            add_hazard(self);
        }
        self.aux[SAFE] = (self.aux[SAFE] - 1).max(0);
        if self.status == Status::Running && self.turn >= TURN_LIMIT {
            self.status = Status::Won;
        }
        self.settle(before);
    }

    /// A simple computer player: try each move and keep the first one that is safe.
    pub fn auto_input(&self) -> Input {
        let player = self.player;
        let aim = self
            .targets
            .iter()
            .copied()
            .min_by_key(|t| (t.x - player.x).abs() + (t.y - player.y).abs());
        let mut order = Vec::new();
        if PUSH_UP {
            order.push(Input::Up);
        }
        if let Some(aim) = aim {
            if aim.x < player.x {
                order.push(Input::Left);
            } else if aim.x > player.x {
                order.push(Input::Right);
            }
            if aim.y < player.y {
                order.push(Input::Up);
            } else if aim.y > player.y {
                order.push(Input::Down);
            }
        }
        order.extend([Input::Wait, Input::Left, Input::Right, Input::Up, Input::Down]);
        for input in order {
            let mut trial = self.clone();
            trial.step(input);
            if trial.status == Status::Running && trial.lives >= self.lives {
                return input;
            }
        }
        Input::Wait
    }
}

fn start_cell() -> Pos {
    Pos {
        x: snap_x(WIDTH / 2),
        y: HEIGHT - 1,
    }
}

fn respawn(game: &mut Game) {
    game.player = start_cell();
    game.velocity = (0, 0);
    game.aux[SAFE] = 10;
}

fn lose_life(game: &mut Game) {
    game.lives = game.lives.saturating_sub(1);
    game.event = "hit";
    game.aux[STREAK] = 0;
    if game.lives == 0 {
        game.status = Status::Lost;
    } else {
        respawn(game);
    }
}

/// A random cell between rows `min_y` and `max_y` in a column the player can use.
fn random_cell(game: &mut Game, min_y: i32, max_y: i32) -> Pos {
    Pos {
        x: snap_x(roll(&mut game.rng, 0, WIDTH - 1)),
        y: roll(&mut game.rng, min_y, max_y),
    }
}

#[allow(dead_code)]
fn take_coins(game: &mut Game, points: u32) {
    let taken = game.collect_targets();
    game.score += taken as u32 * points;
}

/// Keep a few coins on the field.
fn top_up_coins(game: &mut Game) {
    while game.targets.len() < COIN_BASE {
        let cell = random_cell(game, 1, (HEIGHT - 3).max(1));
        if !game.targets.contains(&cell) {
            game.targets.push(cell);
        }
    }
}

/// Lose a life when a hazard shares the player's cell.
fn resolve_contacts(game: &mut Game) {
    if game.hazard_hit() && game.aux[SAFE] == 0 {
        lose_life(game);
    }
}
