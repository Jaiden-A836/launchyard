//! @@title@@ is a small terminal arcade game.
//!
//! Movement is "@@slot.movement.name@@" (@@slot.movement.desc@@), the hazards are
//! "@@slot.hazard.name@@" (@@slot.hazard.desc@@) and the rules follow
//! "@@slot.rules.name@@" (@@slot.rules.desc@@). All randomness comes from a
//! seeded generator, so the same seed always plays out the same way.

pub mod rng;

use rng::Rng;

/// Playfield width in cells.
pub const WIDTH: i32 = @@param.width@@;
/// Playfield height in cells.
pub const HEIGHT: i32 = @@param.height@@;
/// Turn after which a game always ends.
pub const TURN_LIMIT: u32 = @@param.turn_limit@@;
/// Seed used when none is given on the command line.
pub const DEFAULT_SEED: u64 = @@seed@@;

const HAZARD_COUNT: usize = @@param.hazards@@;
const TARGET_COUNT: usize = @@param.targets@@;

/// A player command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// One step towards the top.
    Up,
    /// One step towards the bottom.
    Down,
    /// One step to the left.
    Left,
    /// One step to the right.
    Right,
    /// Let the turn pass.
    Wait,
}

impl Input {
    /// Parse a key: `w`, `a`, `s`, `d` or `.` (wait).
    pub fn from_char(key: char) -> Option<Self> {
        match key.to_ascii_lowercase() {
            'w' => Some(Self::Up),
            's' => Some(Self::Down),
            'a' => Some(Self::Left),
            'd' => Some(Self::Right),
            '.' => Some(Self::Wait),
            _ => None,
        }
    }
}

/// A cell on the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pos {
    /// Column, `0` is the left edge.
    pub x: i32,
    /// Row, `0` is the top edge.
    pub y: i32,
}

/// A moving obstacle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hazard {
    /// Current cell.
    pub pos: Pos,
    /// Horizontal speed in cells per turn.
    pub dx: i32,
    /// Vertical speed in cells per turn.
    pub dy: i32,
}

/// Progress of a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The game is still going.
    Running,
    /// The player met the winning condition.
    Won,
    /// The player lost.
    Lost,
}

/// The complete state of one game.
#[derive(Debug, Clone)]
pub struct Game {
    /// Player position.
    pub player: Pos,
    /// Player momentum, used by movement styles with inertia.
    pub velocity: (i32, i32),
    /// Active hazards.
    pub hazards: Vec<Hazard>,
    /// Collectible targets.
    pub targets: Vec<Pos>,
    /// Points scored so far.
    pub score: u32,
    /// Turns played so far.
    pub turn: u32,
    /// Current wave, starting at 1.
    pub wave: u32,
    /// Whether the game is over.
    pub status: Status,
    rng: Rng,
}

impl Game {
    /// Start a new game.
    pub fn new(seed: u64) -> Self {
        let mut game = Self {
            player: Pos {
                x: snap_x(WIDTH / 2),
                y: HEIGHT - 1,
            },
            velocity: (0, 0),
            hazards: Vec::new(),
            targets: Vec::new(),
            score: 0,
            turn: 0,
            wave: 1,
            status: Status::Running,
            rng: Rng::new(seed),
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
        self.turn += 1;
        apply_movement(self, input);
        advance_hazards(self);
        evaluate_rules(self);
    }

    /// Whether any hazard shares the player's cell.
    pub fn hazard_hit(&self) -> bool {
        self.hazards.iter().any(|hazard| hazard.pos == self.player)
    }

    /// Remove targets on the player's cell and return how many were taken.
    pub fn collect_targets(&mut self) -> usize {
        let before = self.targets.len();
        let player = self.player;
        self.targets.retain(|target| *target != player);
        before - self.targets.len()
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

    /// The field as text: `@` player, `X` hazard, `*` target, `.` empty.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let cell = Pos { x, y };
                let symbol = if cell == self.player {
                    '@'
                } else if self.hazards.iter().any(|hazard| hazard.pos == cell) {
                    'X'
                } else if self.targets.contains(&cell) {
                    '*'
                } else {
                    '.'
                };
                out.push(symbol);
            }
            out.push('\n');
        }
        out
    }

    /// One line describing the current state.
    pub fn summary(&self) -> String {
        format!(
            "status={:?} score={} turn={}/{} wave={}",
            self.status, self.score, self.turn, TURN_LIMIT, self.wave
        )
    }
}

fn roll(rng: &mut Rng, low: i32, high: i32) -> i32 {
    rng.range(i64::from(low), i64::from(high)) as i32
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

#[cfg(test)]
mod tests {
    use super::*;

    fn play_automatically(seed: u64) -> Game {
        let mut game = Game::new(seed);
        while game.status == Status::Running {
            let input = game.auto_input();
            game.step(input);
        }
        game
    }

    fn on_field(pos: Pos) -> bool {
        (0..WIDTH).contains(&pos.x) && (0..HEIGHT).contains(&pos.y)
    }

    #[test]
    fn games_end_by_the_turn_limit() {
        for seed in 0..25 {
            let game = play_automatically(seed);
            assert_ne!(game.status, Status::Running);
            assert!(game.turn <= TURN_LIMIT);
        }
    }

    #[test]
    fn same_seed_plays_out_identically() {
        let a = play_automatically(DEFAULT_SEED);
        let b = play_automatically(DEFAULT_SEED);
        assert_eq!(a.summary(), b.summary());
        assert_eq!(a.render(), b.render());
    }

    #[test]
    fn everything_stays_on_the_field() {
        let keys = [Input::Up, Input::Down, Input::Left, Input::Right, Input::Wait];
        let mut chooser = Rng::new(9);
        let mut game = Game::new(3);
        assert!(on_field(game.player));
        while game.status == Status::Running {
            let key = chooser.pick(&keys).copied().unwrap_or(Input::Wait);
            game.step(key);
            assert!(on_field(game.player), "player left the field: {:?}", game.player);
            assert!(game.hazards.iter().all(|h| on_field(h.pos)), "hazard left the field");
            assert!(game.targets.iter().all(|t| on_field(*t)), "target left the field");
        }
    }

    #[test]
    fn finished_games_ignore_input() {
        let mut game = play_automatically(1);
        let before = game.summary();
        game.step(Input::Up);
        assert_eq!(game.summary(), before);
    }

    #[test]
    fn keys_parse_case_insensitively() {
        assert_eq!(Input::from_char('W'), Some(Input::Up));
        assert_eq!(Input::from_char('.'), Some(Input::Wait));
        assert_eq!(Input::from_char('x'), None);
    }

    #[test]
    fn render_draws_every_cell() {
        let text = Game::new(1).render();
        assert_eq!(text.lines().count(), HEIGHT as usize);
        assert!(text.lines().all(|line| line.chars().count() == WIDTH as usize));
        assert_eq!(text.matches('@').count(), 1);
    }
}
