//! Starts the window of @@title@@.

use std::process::ExitCode;

use @@snake@@::app::App;
use @@snake@@::audio;
use @@snake@@::gui::{open_browser, Server};
use @@snake@@::{Game, Status, DEFAULT_SEED};

const HELP: &str = "@@title@@ - arcade game with synthesized sound

USAGE:
    @@slug@@ [OPTIONS]

OPTIONS:
    --seed <N>    Seed for the game (default: @@seed@@)
    --port <N>    Port for the window (default: any free port)
    --no-open     Do not open the browser; only print the address
    --smoke       Play one automatic game, synthesize the sounds, print a JSON summary
    --help        Show this help
    --version     Show the version

The game opens in your browser. Move with the arrow keys or W A S D,
press Space to pause. Press Ctrl+C in this window to quit.";

enum Command {
    Play { seed: u64, port: u16, open: bool },
    Smoke { seed: u64 },
    Help,
    Version,
}

fn parse_args<I: Iterator<Item = String>>(mut args: I) -> Result<Command, String> {
    let (mut seed, mut port, mut open, mut smoke) = (DEFAULT_SEED, 0u16, true, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--version" | "-V" => return Ok(Command::Version),
            "--no-open" => open = false,
            "--smoke" => smoke = true,
            "--seed" => {
                let value = args.next().ok_or("--seed needs a number")?;
                seed = value.parse().map_err(|_| format!("'{value}' is not a valid seed"))?;
            }
            "--port" => {
                let value = args.next().ok_or("--port needs a number")?;
                port = value.parse().map_err(|_| format!("'{value}' is not a valid port"))?;
            }
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    Ok(if smoke {
        Command::Smoke { seed }
    } else {
        Command::Play { seed, port, open }
    })
}

fn smoke(seed: u64) -> String {
    let mut game = Game::new(seed);
    while game.status == Status::Running {
        let input = game.auto_input();
        game.step(input);
    }
    let sound_bytes: usize = audio::Effect::ALL
        .iter()
        .map(|effect| audio::to_wav(&audio::effect_samples(*effect, seed)).len())
        .sum::<usize>()
        + audio::to_wav(&audio::music_samples(seed)).len();
    format!(
        "{{\"project\":\"@@slug@@\",\"status\":\"{:?}\",\"score\":{},\"turns\":{},\"sound_bytes\":{sound_bytes}}}",
        game.status, game.score, game.turn
    )
}

fn play(seed: u64, port: u16, open: bool) -> Result<(), String> {
    let server = Server::bind(port).map_err(|err| format!("cannot start the window: {err}"))?;
    let url = server.url();
    println!("@@title@@ is running. Open this address if the browser does not start:\n{url}");
    if open && !open_browser(&url) {
        println!("The browser could not be started automatically.");
    }
    let mut app = App::new(seed);
    server
        .serve(None, move |request| app.handle(request))
        .map_err(|err| err.to_string())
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
            println!("{}", smoke(seed));
            ExitCode::SUCCESS
        }
        Ok(Command::Play { seed, port, open }) => match play(seed, port, open) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::FAILURE
            }
        },
        Err(message) => {
            eprintln!("error: {message}\n\nUSAGE: @@slug@@ [OPTIONS]  (try --help)");
            ExitCode::from(2)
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
    fn defaults_open_the_browser() {
        assert!(matches!(parse(&[]), Ok(Command::Play { open: true, port: 0, .. })));
    }

    #[test]
    fn options_are_parsed() {
        assert!(matches!(
            parse(&["--seed", "7", "--port", "8080", "--no-open"]),
            Ok(Command::Play { seed: 7, port: 8080, open: false })
        ));
        assert!(matches!(parse(&["--smoke", "--seed", "3"]), Ok(Command::Smoke { seed: 3 })));
    }

    #[test]
    fn bad_options_are_rejected() {
        assert!(parse(&["--seed"]).is_err());
        assert!(parse(&["--port", "x"]).is_err());
        assert!(parse(&["--nope"]).is_err());
    }

    #[test]
    fn smoke_reports_sound() {
        assert!(smoke(1).contains("\"sound_bytes\":"));
    }
}
