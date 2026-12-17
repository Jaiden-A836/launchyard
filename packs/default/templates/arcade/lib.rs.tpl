//! @@title@@ is a small arcade game that plays in a window, with synthesized sound.
//!
//! Movement is "@@slot.movement.name@@" (@@slot.movement.desc@@), the hazards are
//! "@@slot.hazard.name@@" (@@slot.hazard.desc@@) and the rules follow
//! "@@slot.rules.name@@" (@@slot.rules.desc@@). All randomness comes from a
//! seeded generator, so the same seed always plays out the same way.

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
/// Turn after which a game always ends.
pub const TURN_LIMIT: u32 = @@param.turn_limit@@;
/// Milliseconds between automatic turns in the window.
pub const TICK_MS: u32 = @@param.tick_ms@@;
/// Name of the counter that grows as the game goes on.
pub const LEVEL_NAME: &str = "Wave";
/// Whether the game runs on its own clock (otherwise it waits for each move).
pub const REALTIME: bool = false;
/// Whether Up jumps, which lets the window send Up together with Left or Right.
pub const JUMPING: bool = false;
/// Seed used when none is given on the command line.
pub const DEFAULT_SEED: u64 = @@seed@@;

const HAZARD_COUNT: usize = @@param.hazards@@;
const TARGET_COUNT: usize = @@param.targets@@;

impl Game {
    /// Start a new game.
    pub fn new(seed: u64) -> Self {
        let mut game = Self::empty(seed);
        game.player = Pos {
            x: snap_x(WIDTH / 2),
            y: HEIGHT - 1,
        };
        for _ in 0..HAZARD_COUNT {
            spawn_hazard(&mut game);
        }
        spawn_targets(&mut game);
        game
    }

    /// Play one turn. Does nothing once the game is over.
    pub fn step(&mut self, input: Input) {
        if self.status != Status::Running {
            return;
        }
        let before = self.score;
        self.event = "move";
        self.turn += 1;
        apply_movement(self, input);
        advance_hazards(self);
        evaluate_rules(self);
        self.settle(before);
    }

    /// Milliseconds until the next automatic turn; later waves are faster.
    pub fn tick_ms(&self) -> u32 {
        ramp_tick(TICK_MS, self.wave)
    }

    /// A simple computer player: walk towards the nearest target.
    pub fn auto_input(&self) -> Input {
        let nearest = self
            .targets
            .iter()
            .min_by_key(|t| (t.x - self.player.x).abs() + (t.y - self.player.y).abs());
        let Some(target) = nearest else {
            return Input::Wait;
        };
        let (dx, dy) = (target.x - self.player.x, target.y - self.player.y);
        match (dx.abs() >= dy.abs(), dx.signum(), dy.signum()) {
            (true, 1, _) => Input::Right,
            (true, -1, _) => Input::Left,
            (_, _, 1) => Input::Down,
            (_, _, -1) => Input::Up,
            _ => Input::Wait,
        }
    }
}

/// A random cell between rows `min_y` and `max_y` that is not under the player.
fn random_cell(game: &mut Game, min_y: i32, max_y: i32) -> Pos {
    let mut cell = Pos { x: 0, y: min_y };
    for _ in 0..16 {
        cell = Pos {
            x: snap_x(roll(&mut game.rng, 0, WIDTH - 1)),
            y: roll(&mut game.rng, min_y, max_y),
        };
        if cell != game.player {
            break;
        }
    }
    cell
}

@@> movement@@

@@> hazard@@

@@> rules@@

