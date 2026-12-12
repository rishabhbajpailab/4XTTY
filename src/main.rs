//! 4XTTY: a terminal 4X game.

mod app;
mod core;
mod mapgen;
mod save;
mod ui;

use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: &str = "\
4xtty: a small 4X strategy game for your terminal

Usage: 4xtty [--new] [--seed N] [--rivals N] [--ascii] [--no-color] [--save PATH]

With no options, continues your last game (or starts one).

Options:
  --new        start a new game even if a saved one exists
  --seed N     start a new game from seed N (same seed, same world)
  --rivals N   number of AI rivals in a new game, 1 to 3 (default 2)
  --ascii      use plain ASCII glyphs only
  --no-color   no colours (also when NO_COLOR is set)
  --save PATH  save file to use instead of the default
  -h, --help show this help";

pub fn random_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    core::rng::mix64(nanos) % 1_000_000
}

struct Args {
    seed: Option<u64>,
    rivals: usize,
    ascii: bool,
    no_color: bool,
    new: bool,
    save: Option<PathBuf>,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut parsed = Args {
        seed: None,
        rivals: 2,
        ascii: false,
        no_color: std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()),
        new: false,
        save: None,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => {
                let v = args.next().ok_or("--seed needs a number")?;
                parsed.seed = Some(v.parse().map_err(|_| format!("bad seed: {v}"))?);
            }
            "--rivals" => {
                let v = args.next().ok_or("--rivals needs a number")?;
                parsed.rivals = match v.parse() {
                    Ok(n @ 1..=3) => n,
                    _ => return Err(format!("--rivals must be 1, 2 or 3, not {v}")),
                };
            }
            "--ascii" => parsed.ascii = true,
            "--no-color" | "--no-colour" => parsed.no_color = true,
            "--new" => parsed.new = true,
            "--save" => {
                let v = args.next().ok_or("--save needs a path")?;
                parsed.save = Some(PathBuf::from(v));
            }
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
    let save_path = args.save.clone().or_else(save::default_path);
    let mut app = start(&args, save_path.as_deref());
    app.no_color = args.no_color;
    app.save_path = save_path;

    // `ratatui::init` enters the alternate screen, enables raw mode and
    // installs a panic hook that restores the terminal before printing.
    let mut terminal = ratatui::init();
    let result = app.run(&mut terminal);
    ratatui::restore();
    app.autosave();
    result
}

/// Resume the saved game unless a new one was asked for (or it's finished).
fn start(args: &Args, path: Option<&std::path::Path>) -> app::App {
    let fresh = || {
        app::App::new(
            args.seed.unwrap_or_else(random_seed),
            args.ascii,
            args.rivals,
        )
    };
    if args.new || args.seed.is_some() {
        return fresh();
    }
    let Some(path) = path else { return fresh() };
    match save::load(path) {
        save::Loaded::Game(g) if g.outcome.is_none() => app::App::resume(*g, args.ascii),
        save::Loaded::Unreadable { reason, backup } => {
            let mut app = fresh();
            app.status = Some(format!(
                "Old save could not be read ({reason}); kept at {}",
                backup.display()
            ));
            app
        }
        _ => fresh(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &[&str]) -> Result<Args, String> {
        parse_args(s.iter().map(|s| s.to_string()))
    }

    #[test]
    fn parses_seed_and_ascii() {
        let a = parse(&[
            "--seed",
            "42",
            "--ascii",
            "--rivals",
            "3",
            "--new",
            "--no-color",
        ])
        .unwrap();
        assert_eq!(a.seed, Some(42));
        assert!(a.new && a.no_color);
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
