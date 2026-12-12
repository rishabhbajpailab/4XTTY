//! Saving and loading games under the user's own data directory.
//!
//! Nothing here needs elevated permissions: files live in per-user folders
//! and are written to a temporary file first, then renamed into place, so a
//! killed terminal or tmux pane never leaves a half-written save.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::game::Game;

/// Bump when the save format changes incompatibly.
pub const SAVE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct SaveFile {
    version: u32,
    game: Game,
}

/// Per-user data folder for 4xtty:
/// - Linux and other Unix: `$XDG_DATA_HOME/4xtty` or `~/.local/share/4xtty`
/// - macOS: `~/Library/Application Support/4xtty`
/// - Windows: `%APPDATA%\4xtty`
pub fn data_dir() -> Option<PathBuf> {
    let env = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        env("APPDATA")?
    } else if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support")
    } else {
        match env("XDG_DATA_HOME").filter(|p| p.is_absolute()) {
            Some(p) => p,
            None => env("HOME")?.join(".local/share"),
        }
    };
    Some(base.join("4xtty"))
}

pub fn default_path() -> Option<PathBuf> {
    data_dir().map(|d| d.join("save.json"))
}

pub fn save(game: &Game, path: &Path) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let file = SaveFile {
        version: SAVE_VERSION,
        game: game.clone(),
    };
    let json = serde_json::to_vec(&file).map_err(io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, path)
}

#[derive(Debug)]
pub enum Loaded {
    /// No save file yet.
    Missing,
    Game(Box<Game>),
    /// The file exists but can't be used; it was moved aside to `backup`.
    Unreadable {
        reason: String,
        backup: PathBuf,
    },
}

pub fn load(path: &Path) -> Loaded {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Loaded::Missing,
        Err(e) => return set_aside(path, e.to_string()),
    };
    #[derive(Deserialize)]
    struct Header {
        version: u32,
    }
    match serde_json::from_slice::<Header>(&bytes) {
        Ok(h) if h.version != SAVE_VERSION => {
            return set_aside(
                path,
                format!(
                    "save is format v{}, this build reads v{SAVE_VERSION}",
                    h.version
                ),
            );
        }
        Err(e) => return set_aside(path, e.to_string()),
        Ok(_) => {}
    }
    match serde_json::from_slice::<SaveFile>(&bytes) {
        Ok(f) => Loaded::Game(Box::new(f.game)),
        Err(e) => set_aside(path, e.to_string()),
    }
}

/// Keep an unusable save as `save.json.bak` instead of overwriting it.
fn set_aside(path: &Path, reason: String) -> Loaded {
    let backup = path.with_extension("json.bak");
    let _ = fs::rename(path, &backup);
    Loaded::Unreadable { reason, backup }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::game::Command;
    use crate::mapgen;

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("4xtty-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("save.json")
    }

    #[test]
    fn round_trip_keeps_the_game() {
        let path = temp_path("roundtrip");
        let mut g = Game::new(mapgen::generate(9, 60, 30), 2);
        for _ in 0..5 {
            g.apply(Command::EndTurn).unwrap();
        }
        save(&g, &path).unwrap();
        assert!(!path.with_extension("json.tmp").exists());
        let Loaded::Game(back) = load(&path) else {
            panic!("expected a game");
        };
        assert_eq!(back.turn, g.turn);
        assert_eq!(back.units, g.units);
        assert_eq!(back.cities, g.cities);
        assert_eq!(back.log, g.log);
        // The loaded game keeps playing identically (RNG state is saved).
        let mut a = g.clone();
        let mut b = *back;
        for _ in 0..10 {
            a.apply(Command::EndTurn).unwrap();
            b.apply(Command::EndTurn).unwrap();
        }
        assert_eq!(a.units, b.units);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn missing_file_is_missing() {
        assert!(matches!(load(&temp_path("missing")), Loaded::Missing));
    }

    #[test]
    fn bad_or_old_saves_are_set_aside() {
        let path = temp_path("bad");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"{not json").unwrap();
        assert!(matches!(load(&path), Loaded::Unreadable { .. }));
        assert!(!path.exists());
        assert!(path.with_extension("json.bak").exists());

        fs::write(&path, br#"{"version": 999, "game": {}}"#).unwrap();
        let Loaded::Unreadable { reason, .. } = load(&path) else {
            panic!("expected unreadable");
        };
        assert!(reason.contains("v999"), "{reason}");
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
