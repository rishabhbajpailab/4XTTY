//! 4XTTY: a terminal 4X game.

mod app;
mod core;
mod mapgen;
mod ui;

use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "\
4xtty: a small 4X strategy game for your terminal

Usage: 4xtty [--seed N] [--ascii]

Options:
  --seed N   generate the world from seed N (same seed, same world)
  --ascii    use plain ASCII glyphs only
  -h, --help show this help";

pub fn random_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    core::rng::mix64(nanos) % 1_000_000
}

struct Args {
    seed: u64,
    ascii: bool,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut parsed = Args {
        seed: random_seed(),
        ascii: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => {
                let v = args.next().ok_or("--seed needs a number")?;
                parsed.seed = v.parse().map_err(|_| format!("bad seed: {v}"))?;
            }
            "--ascii" => parsed.ascii = true,
            "-h" | "--help" => return Err(USAGE.to_string()),
            other => return Err(format!("unknown argument: {other}\n\n{USAGE}")),
        }
    }
    Ok(parsed)
}

fn main() -> io::Result<()> {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(msg) => {
            println!("{msg}");
            return Ok(());
        }
    };
    // `ratatui::init` enters the alternate screen, enables raw mode and
    // installs a panic hook that restores the terminal before printing.
    let mut terminal = ratatui::init();
    let result = app::App::new(args.seed, args.ascii).run(&mut terminal);
    ratatui::restore();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &[&str]) -> Result<Args, String> {
        parse_args(s.iter().map(|s| s.to_string()))
    }

    #[test]
    fn parses_seed_and_ascii() {
        let a = parse(&["--seed", "42", "--ascii"]).unwrap();
        assert_eq!(a.seed, 42);
        assert!(a.ascii);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&["--seed"]).is_err());
        assert!(parse(&["--seed", "x"]).is_err());
        assert!(parse(&["--nope"]).is_err());
    }
}
