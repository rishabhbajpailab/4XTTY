//! Application shell: the event loop, input modes and UI-only state.

use std::io;
use std::path::PathBuf;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};

use crate::core::game::{Command, Game, HUMAN};
use crate::core::map::Pos;
use crate::mapgen;
use crate::save;
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Keys order the selected unit.
    Units,
    /// Keys move a free cursor to inspect the map.
    Look,
    /// Keys move a cursor to choose a travel destination.
    Goto,
}

#[derive(Debug)]
pub struct App {
    pub game: Game,
    pub mode: Mode,
    pub selected: Option<u32>,
    pub cursor: Pos,
    /// Top-left map tile shown in the viewport.
    pub camera: Pos,
    pub ascii: bool,
    pub show_help: bool,
    pub show_tech: bool,
    pub show_scores: bool,
    pub show_log: bool,
    /// "Welcome back" summary shown when resuming a saved game.
    pub welcome: bool,
    /// Strip all colours when drawing (--no-color / NO_COLOR).
    pub no_color: bool,
    /// Where to autosave; `None` disables saving.
    pub save_path: Option<PathBuf>,
    save_failed: bool,
    /// Feedback for the last key press (errors, hints).
    pub status: Option<String>,
    pub should_quit: bool,
}

impl App {
    pub fn new(seed: u64, ascii: bool, rivals: usize) -> Self {
        let map = mapgen::generate(seed, mapgen::DEFAULT_WIDTH, mapgen::DEFAULT_HEIGHT);
        Self::with_game(Game::new(map, rivals), ascii)
    }

    /// Continue a saved game.
    pub fn resume(game: Game, ascii: bool) -> Self {
        let mut app = Self::with_game(game, ascii);
        app.welcome = true;
        app
    }

    fn with_game(game: Game, ascii: bool) -> Self {
        let mut app = Self {
            game,
            mode: Mode::Units,
            selected: None,
            cursor: Pos::default(),
            camera: Pos::default(),
            ascii,
            show_help: false,
            show_tech: false,
            show_scores: false,
            show_log: false,
            welcome: false,
            no_color: false,
            save_path: None,
            save_failed: false,
            status: None,
            should_quit: false,
        };
        app.select_next(None);
        app
    }

    /// Draw and handle input until the player quits.
    ///
    /// Blocks on input, so an idle game in a background tmux tab uses no CPU.
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        while !self.should_quit {
            terminal.draw(|frame| ui::draw(frame, self))?;
            if let Event::Key(key) = event::read()? {
                self.handle_key(key);
                self.autosave();
            }
        }
        Ok(())
    }

    /// Save after every action so closing the pane never loses progress.
    pub fn autosave(&mut self) {
        let Some(path) = &self.save_path else { return };
        match save::save(&self.game, path) {
            Ok(()) => self.save_failed = false,
            Err(e) => {
                // Say so once, not on every key press.
                if !self.save_failed {
                    self.status = Some(format!("Autosave failed: {e}"));
                }
                self.save_failed = true;
            }
        }
    }

    /// Start a fresh game, keeping display and save settings.
    fn restart(&mut self) {
        let mut fresh = Self::new(
            crate::random_seed(),
            self.ascii,
            self.game.players.len() - 1,
        );
        fresh.no_color = self.no_color;
        fresh.save_path = self.save_path.take();
        *self = fresh;
    }

    fn select_next(&mut self, after: Option<u32>) {
        self.selected = self.game.next_ready_unit(after);
        if let Some(u) = self.selected.and_then(|id| self.game.unit(id)) {
            self.cursor = u.pos;
        }
    }

    /// Run a command, show any error, and move on to the next unit if this
    /// one is done for the turn.
    fn exec(&mut self, cmd: Command) {
        match self.game.apply(cmd) {
            Ok(()) => self.status = None,
            Err(e) => self.status = Some(e),
        }
        let current = self.selected;
        let still_ready = current
            .and_then(|id| self.game.unit(id))
            .is_some_and(|u| u.is_ready());
        if still_ready {
            if let Some(u) = current.and_then(|id| self.game.unit(id)) {
                self.cursor = u.pos;
            }
        } else {
            self.select_next(current);
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        if self.game.outcome.is_some() {
            // Game over: the score screen stays up; only quit or restart.
            match key.code {
                KeyCode::Char('q') => self.should_quit = true,
                KeyCode::Char('N') => {
                    self.restart();
                }
                _ => {}
            }
            return;
        }
        if self.show_help || self.show_tech || self.show_scores || self.show_log || self.welcome {
            self.show_help = false;
            self.show_tech = false;
            self.show_scores = false;
            self.show_log = false;
            self.welcome = false;
            return;
        }
        match key.code {
            KeyCode::Char('q') => return self.should_quit = true,
            KeyCode::Char('?') => return self.show_help = true,
            KeyCode::Char('t') => return self.show_tech = true,
            KeyCode::Char('v') => return self.show_scores = true,
            KeyCode::Char('m') => return self.show_log = true,
            KeyCode::Char('B') => {
                self.buy();
                return;
            }
            KeyCode::Char('N') => {
                self.restart();
                return;
            }
            KeyCode::Char('e') => {
                self.end_turn();
                return;
            }
            KeyCode::Char('p') => {
                self.cycle_production();
                return;
            }
            _ => {}
        }
        let dir = direction(key.code);
        match self.mode {
            Mode::Units => self.unit_key(key.code, dir),
            Mode::Look | Mode::Goto => self.cursor_key(key.code, dir),
        }
    }

    fn unit_key(&mut self, code: KeyCode, dir: Option<(i32, i32)>) {
        let Some(unit) = self.selected else {
            // Nobody needs orders: keys browse the map, Enter ends the turn.
            match code {
                KeyCode::Enter => self.end_turn(),
                KeyCode::Char('x') => self.mode = Mode::Look,
                _ => {
                    if let Some((dx, dy)) = dir {
                        self.move_cursor(dx, dy);
                    }
                }
            }
            return;
        };
        if let Some((dx, dy)) = dir {
            if dx.abs() <= 1 && dy.abs() <= 1 {
                self.exec(Command::Step { unit, dx, dy });
            }
            return;
        }
        match code {
            KeyCode::Char('f') => self.exec(Command::FoundCity { unit }),
            KeyCode::Char('i') => self.exec(Command::Improve { unit }),
            KeyCode::Char('s') | KeyCode::Char(' ') => self.exec(Command::Skip { unit }),
            KeyCode::Char('g') => {
                self.mode = Mode::Goto;
                self.status = Some("Pick a destination, then Enter or g".into());
            }
            KeyCode::Char('x') => self.mode = Mode::Look,
            KeyCode::Tab => self.select_next(Some(unit)),
            _ => {}
        }
    }

    fn cursor_key(&mut self, code: KeyCode, dir: Option<(i32, i32)>) {
        if let Some((dx, dy)) = dir {
            self.move_cursor(dx, dy);
            return;
        }
        match (self.mode, code) {
            (Mode::Goto, KeyCode::Enter | KeyCode::Char('g')) => {
                self.mode = Mode::Units;
                if let Some(unit) = self.selected {
                    let target = self.cursor;
                    self.exec(Command::Goto { unit, target });
                }
            }
            (Mode::Look, KeyCode::Enter) => {
                // Select (and wake) one of our units under the cursor.
                let id = self
                    .game
                    .units_at(self.cursor)
                    .find(|u| u.owner == HUMAN)
                    .map(|u| u.id);
                if let Some(unit) = id {
                    self.selected = Some(unit);
                    self.mode = Mode::Units;
                    self.exec(Command::Wake { unit });
                }
            }
            (_, KeyCode::Char('x')) => {
                self.mode = Mode::Units;
                self.status = None;
                match self.selected.and_then(|id| self.game.unit(id)) {
                    Some(u) => self.cursor = u.pos,
                    None => self.select_next(None),
                }
            }
            _ => {}
        }
    }

    fn end_turn(&mut self) {
        self.mode = Mode::Units;
        self.exec(Command::EndTurn);
        self.select_next(None);
        if self.selected.is_none() {
            self.status = Some("No units need orders".into());
        }
    }

    fn city_under_cursor(&mut self) -> Option<u32> {
        let city = self
            .game
            .city_at(self.cursor)
            .filter(|c| c.owner == HUMAN)
            .map(|c| c.id);
        if city.is_none() {
            self.status = Some("Put the cursor on one of your cities (x to look)".into());
        }
        city
    }

    fn cycle_production(&mut self) {
        if let Some(city) = self.city_under_cursor() {
            let _ = self.game.apply(Command::CycleProduction { city });
        }
    }

    fn buy(&mut self) {
        if let Some(city) = self.city_under_cursor() {
            self.status = self.game.apply(Command::Buy { city }).err();
        }
    }

    pub fn move_cursor(&mut self, dx: i32, dy: i32) {
        let clamp = |v: u16, d: i32, max: u16| (v as i32 + d).clamp(0, max as i32 - 1) as u16;
        self.cursor.x = clamp(self.cursor.x, dx, self.game.map.width);
        self.cursor.y = clamp(self.cursor.y, dy, self.game.map.height);
    }

    /// Scroll the camera just enough to keep the cursor visible with a margin,
    /// never showing space past the map edge.
    pub fn follow_cursor(&mut self, view_w: u16, view_h: u16) {
        let map = &self.game.map;
        self.camera.x = follow_axis(self.camera.x, self.cursor.x, view_w, map.width);
        self.camera.y = follow_axis(self.camera.y, self.cursor.y, view_h, map.height);
    }
}

/// Direction keys: hjkl/arrows, yubn diagonals, HJKL for 5 tiles.
fn direction(code: KeyCode) -> Option<(i32, i32)> {
    Some(match code {
        KeyCode::Left | KeyCode::Char('h') => (-1, 0),
        KeyCode::Right | KeyCode::Char('l') => (1, 0),
        KeyCode::Up | KeyCode::Char('k') => (0, -1),
        KeyCode::Down | KeyCode::Char('j') => (0, 1),
        KeyCode::Char('y') => (-1, -1),
        KeyCode::Char('u') => (1, -1),
        KeyCode::Char('b') => (-1, 1),
        KeyCode::Char('n') => (1, 1),
        KeyCode::Char('H') => (-5, 0),
        KeyCode::Char('L') => (5, 0),
        KeyCode::Char('K') => (0, -5),
        KeyCode::Char('J') => (0, 5),
        _ => return None,
    })
}

fn follow_axis(cam: u16, cur: u16, view: u16, size: u16) -> u16 {
    if view >= size {
        return 0;
    }
    let margin = (view / 4).min(4);
    let mut cam = cam;
    if cur < cam + margin {
        cam = cur.saturating_sub(margin);
    } else if cur + margin >= cam + view {
        cam = cur + margin + 1 - view;
    }
    cam.min(size - view)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::city::Build;
    use crate::core::unit::UnitKind;
    use ratatui::crossterm::event::KeyModifiers;

    fn press(app: &mut App, c: KeyCode) {
        app.handle_key(KeyEvent::new(c, KeyModifiers::NONE));
    }

    fn key(app: &mut App, c: char) {
        press(app, KeyCode::Char(c));
    }

    fn selected_kind(app: &App) -> Option<UnitKind> {
        app.selected
            .and_then(|id| app.game.unit(id))
            .map(|u| u.kind)
    }

    #[test]
    fn q_quits_and_esc_does_not() {
        let mut app = App::new(1, false, 2);
        press(&mut app, KeyCode::Esc);
        assert!(!app.should_quit);
        key(&mut app, 'q');
        assert!(app.should_quit);
    }

    #[test]
    fn starts_with_settler_selected_and_f_founds_a_city() {
        let mut app = App::new(42, false, 2);
        assert_eq!(selected_kind(&app), Some(UnitKind::Settler));
        key(&mut app, 'f');
        assert!(app.game.cities.iter().any(|c| c.owner == HUMAN));
        assert_eq!(selected_kind(&app), Some(UnitKind::Warrior));
    }

    #[test]
    fn skipping_everyone_then_enter_ends_the_turn() {
        let mut app = App::new(42, false, 2);
        for _ in 0..3 {
            key(&mut app, 's');
        }
        assert_eq!(app.selected, None);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.game.turn, 2);
        assert_eq!(selected_kind(&app), Some(UnitKind::Settler));
    }

    #[test]
    fn look_mode_moves_cursor_not_units() {
        let mut app = App::new(42, false, 2);
        let before = app.game.units.clone();
        key(&mut app, 'x');
        assert_eq!(app.mode, Mode::Look);
        key(&mut app, 'L');
        assert_eq!(app.game.units, before);
        key(&mut app, 'x');
        assert_eq!(app.mode, Mode::Units);
    }

    #[test]
    fn p_cycles_production_and_b_buys_on_city_under_cursor() {
        let mut app = App::new(42, false, 2);
        key(&mut app, 'f');
        let i = app
            .game
            .cities
            .iter()
            .position(|c| c.owner == HUMAN)
            .unwrap();
        app.cursor = app.game.cities[i].pos;
        key(&mut app, 'p');
        assert_eq!(app.game.cities[i].producing, Build::Unit(UnitKind::Settler));
        app.game.players[0].gold = 500;
        key(&mut app, 'B');
        assert_eq!(app.game.cities[i].prod, 30);
    }

    #[test]
    fn game_over_only_accepts_quit_and_new_game() {
        let mut app = App::new(1, false, 2);
        app.game.outcome = Some(crate::core::game::Outcome::Lost("test".into()));
        key(&mut app, 'e');
        assert_eq!(app.game.turn, 1);
        key(&mut app, 'N');
        assert!(app.game.outcome.is_none());
        app.game.outcome = Some(crate::core::game::Outcome::Lost("test".into()));
        key(&mut app, 'q');
        assert!(app.should_quit);
    }

    #[test]
    fn autosave_writes_and_new_game_keeps_settings() {
        let dir = std::env::temp_dir().join(format!("4xtty-app-{}", std::process::id()));
        let path = dir.join("save.json");
        let mut app = App::new(42, false, 2);
        app.save_path = Some(path.clone());
        app.no_color = true;
        key(&mut app, 'f');
        app.autosave();
        let save::Loaded::Game(g) = save::load(&path) else {
            panic!("no save written");
        };
        assert!(g.cities.iter().any(|c| c.owner == HUMAN));
        key(&mut app, 'N');
        assert_eq!(app.save_path.as_deref(), Some(path.as_path()));
        assert!(app.no_color);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn resume_shows_welcome_once() {
        let game = App::new(42, false, 2).game;
        let mut app = App::resume(game, false);
        assert!(app.welcome);
        let before = app.game.units.clone();
        key(&mut app, 'l');
        assert!(!app.welcome);
        assert_eq!(app.game.units, before, "the key only closed the summary");
    }

    #[test]
    fn t_opens_tech_overlay() {
        let mut app = App::new(1, false, 2);
        key(&mut app, 't');
        assert!(app.show_tech);
        key(&mut app, 'j');
        assert!(!app.show_tech);
    }

    #[test]
    fn help_overlay_swallows_next_key() {
        let mut app = App::new(1, false, 2);
        key(&mut app, '?');
        assert!(app.show_help);
        key(&mut app, 'q');
        assert!(!app.should_quit && !app.show_help);
    }

    #[test]
    fn camera_follows_cursor_within_map() {
        assert_eq!(follow_axis(0, 10, 20, 60), 0);
        assert_eq!(follow_axis(0, 30, 20, 60), 15);
        assert_eq!(follow_axis(15, 59, 20, 60), 40);
        assert_eq!(follow_axis(40, 2, 20, 60), 0);
        assert_eq!(follow_axis(5, 3, 80, 60), 0);
    }
}
