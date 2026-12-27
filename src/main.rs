use std::env;
use std::error::Error;
use std::fs;
use std::process::ExitCode;

use awesome::engine;
use awesome::game::Game;

fn main() -> ExitCode {
    let path = env::args().nth(1).unwrap_or_else(|| "game.txt".into());
    match play(&path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{path}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn play(path: &str) -> Result<(), Box<dyn Error>> {
    let game: Game = fs::read_to_string(path)?.parse()?;
    engine::run(game)
}
