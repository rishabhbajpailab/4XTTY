//! 4XTTY: a terminal 4X game.

mod app;
mod core;
mod mapgen;
mod ui;

use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "\
4xtty: a small 4X strategy game for your terminal

Usage: 4xtty [--seed N] [--rivals N] [--ascii]

Options:
  --seed N     generate the world from seed N (same seed, same world)
  --rivals N   number of AI rivals, 1 to 3 (default 2)
  --ascii      use plain ASCII glyphs only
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
    rivals: usize,
    ascii: bool,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut parsed = Args {
        seed: random_seed(),
        rivals: 2,
        ascii: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => {
                let v = args.next().ok_or("--seed needs a number")?;
                parsed.seed = v.parse().map_err(|_| format!("bad seed: {v}"))?;
            }
            "--rivals" => {
                let v = args.next().ok_or("--rivals needs a number")?;
                parsed.rivals = match v.parse() {
                    Ok(n @ 1..=3) => n,
                    _ => return Err(format!("--rivals must be 1, 2 or 3, not {v}")),
                };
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
    let result = app::App::new(args.seed, args.ascii, args.rivals).run(&mut terminal);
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
        let a = parse(&["--seed", "42", "--ascii", "--rivals", "3"]).unwrap();
        assert_eq!(a.seed, 42);
        assert_eq!(a.rivals, 3);
        assert!(a.ascii);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&["--seed"]).is_err());
        assert!(parse(&["--seed", "x"]).is_err());
        assert!(parse(&["--nope"]).is_err());
        assert!(parse(&["--rivals", "4"]).is_err());
    }
}
