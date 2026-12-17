//! Command line front end of @@title@@.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;

use @@snake@@::{Game, Input, Status, DEFAULT_SEED, HEIGHT, TURN_LIMIT, WIDTH};

const ACCENT: &str = "\x1b[38;2;@@slot.theme.accent_rgb@@m";
const RESET: &str = "\x1b[0m";

const HELP: &str = "@@title@@ - terminal arcade game

USAGE:
    @@slug@@ [OPTIONS]

OPTIONS:
    --seed <N>    Seed for the game (default: @@seed@@)
    --auto        Let the computer player play and print the result
    --smoke       Run one automatic game and print a JSON summary
    --help        Show this help
    --version     Show the version

CONTROLS:
    w a s d       Move up, left, down, right
    .             Wait one turn
    q             Quit

Several keys can be typed before pressing Enter.";

enum Command {
    Play { seed: u64, auto: bool },
    Smoke { seed: u64 },
    Help,
    Version,
}

fn parse_args<I: Iterator<Item = String>>(mut args: I) -> Result<Command, String> {
    let mut seed = DEFAULT_SEED;
    let (mut auto, mut smoke) = (false, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--version" | "-V" => return Ok(Command::Version),
            "--auto" => auto = true,
            "--smoke" => smoke = true,
            "--seed" => {
                let value = args.next().ok_or("--seed needs a number")?;
                seed = value
                    .parse()
                    .map_err(|_| format!("'{value}' is not a valid seed"))?;
            }
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    Ok(if smoke {
        Command::Smoke { seed }
    } else {
        Command::Play { seed, auto }
    })
}

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!("@@slug@@ {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::Smoke { seed }) => {
            let game = play_automatically(seed);
            println!(
                "{{\"project\":\"@@slug@@\",\"status\":\"{:?}\",\"score\":{},\"turns\":{}}}",
                game.status, game.score, game.turn
            );
            ExitCode::SUCCESS
        }
        Ok(Command::Play { seed, auto: true }) => {
            let game = play_automatically(seed);
            print_board(&game);
            ExitCode::SUCCESS
        }
        Ok(Command::Play { seed, auto: false }) => match play_interactively(seed) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Err(message) => {
            eprintln!("error: {message}\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}

fn play_automatically(seed: u64) -> Game {
    let mut game = Game::new(seed);
    while game.status == Status::Running {
        let input = game.auto_input();
        game.step(input);
    }
    game
}

fn print_board(game: &Game) {
    println!("{ACCENT}@@title@@{RESET}  {WIDTH}x{HEIGHT}, {TURN_LIMIT} turns");
    println!("{ACCENT}{}{RESET}", game.render());
    println!("{}", game.summary());
}

fn play_interactively(seed: u64) -> io::Result<()> {
    let mut game = Game::new(seed);
    let mut lines = io::stdin().lock().lines();
    loop {
        print_board(&game);
        if game.status != Status::Running {
            return Ok(());
        }
        print!("move [w a s d, . to wait, q to quit]> ");
        io::stdout().flush()?;
        let Some(line) = lines.next() else {
            return Ok(());
        };
        for key in line?.chars() {
            if key.eq_ignore_ascii_case(&'q') {
                return Ok(());
            }
            if let Some(input) = Input::from_char(key) {
                game.step(input);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, String> {
        parse_args(args.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn parses_flags() {
        assert!(matches!(parse(&["--smoke", "--seed", "7"]), Ok(Command::Smoke { seed: 7 })));
        assert!(matches!(parse(&["--auto"]), Ok(Command::Play { auto: true, .. })));
        assert!(matches!(parse(&[]), Ok(Command::Play { auto: false, .. })));
        assert!(matches!(parse(&["--help"]), Ok(Command::Help)));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&["--seed"]).is_err());
        assert!(parse(&["--seed", "x"]).is_err());
        assert!(parse(&["--bogus"]).is_err());
    }
}
