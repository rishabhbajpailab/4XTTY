//! Application shell: owns the event loop and top-level state.

use std::io;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};

use crate::core::map::Map;
use crate::mapgen;
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    pub x: u16,
    pub y: u16,
}

#[derive(Debug)]
pub struct App {
    pub map: Map,
    pub cursor: Pos,
    /// Top-left map tile shown in the viewport.
    pub camera: Pos,
    pub ascii: bool,
    pub turn: u32,
    pub should_quit: bool,
}

impl App {
    pub fn new(seed: u64, ascii: bool) -> Self {
        let map = mapgen::generate(seed, mapgen::DEFAULT_WIDTH, mapgen::DEFAULT_HEIGHT);
        let cursor = Pos {
            x: map.width / 2,
            y: map.height / 2,
        };
        Self {
            map,
            cursor,
            camera: Pos::default(),
            ascii,
            turn: 1,
            should_quit: false,
        }
    }

    /// Draw and handle input until the player quits.
    ///
    /// Blocks on input, so an idle game in a background tmux tab uses no CPU.
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        while !self.should_quit {
            terminal.draw(|frame| ui::draw(frame, self))?;
            if let Event::Key(key) = event::read()? {
                self.handle_key(key);
            }
        }
        Ok(())
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        let step = |dx, dy| (dx, dy);
        let delta = match key.code {
            KeyCode::Char('q') => {
                self.should_quit = true;
                None
            }
            KeyCode::Char('r') => {
                self.new_world(crate::random_seed());
                None
            }
            KeyCode::Left | KeyCode::Char('h') => Some(step(-1, 0)),
            KeyCode::Right | KeyCode::Char('l') => Some(step(1, 0)),
            KeyCode::Up | KeyCode::Char('k') => Some(step(0, -1)),
            KeyCode::Down | KeyCode::Char('j') => Some(step(0, 1)),
            KeyCode::Char('y') => Some(step(-1, -1)),
            KeyCode::Char('u') => Some(step(1, -1)),
            KeyCode::Char('b') => Some(step(-1, 1)),
            KeyCode::Char('n') => Some(step(1, 1)),
            KeyCode::Char('H') => Some(step(-5, 0)),
            KeyCode::Char('L') => Some(step(5, 0)),
            KeyCode::Char('K') => Some(step(0, -5)),
            KeyCode::Char('J') => Some(step(0, 5)),
            _ => None,
        };
        if let Some((dx, dy)) = delta {
            self.move_cursor(dx, dy);
        }
    }

    pub fn move_cursor(&mut self, dx: i32, dy: i32) {
        let clamp = |v: u16, d: i32, max: u16| (v as i32 + d).clamp(0, max as i32 - 1) as u16;
        self.cursor.x = clamp(self.cursor.x, dx, self.map.width);
        self.cursor.y = clamp(self.cursor.y, dy, self.map.height);
    }

    pub fn new_world(&mut self, seed: u64) {
        *self = Self::new(seed, self.ascii);
    }

    /// Scroll the camera just enough to keep the cursor visible with a margin,
    /// never showing space past the map edge.
    pub fn follow_cursor(&mut self, view_w: u16, view_h: u16) {
        self.camera.x = follow_axis(self.camera.x, self.cursor.x, view_w, self.map.width);
        self.camera.y = follow_axis(self.camera.y, self.cursor.y, view_h, self.map.height);
    }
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
    use ratatui::crossterm::event::KeyModifiers;

    fn press(app: &mut App, c: KeyCode) {
        app.handle_key(KeyEvent::new(c, KeyModifiers::NONE));
    }

    #[test]
    fn q_quits() {
        let mut app = App::new(1, false);
        press(&mut app, KeyCode::Char('q'));
        assert!(app.should_quit);
    }

    #[test]
    fn esc_does_not_quit() {
        let mut app = App::new(1, false);
        press(&mut app, KeyCode::Esc);
        assert!(!app.should_quit);
    }

    #[test]
    fn cursor_moves_and_clamps() {
        let mut app = App::new(1, false);
        let start = app.cursor;
        press(&mut app, KeyCode::Char('l'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(
            app.cursor,
            Pos {
                x: start.x + 1,
                y: start.y + 1
            }
        );
        for _ in 0..100 {
            press(&mut app, KeyCode::Char('y'));
        }
        assert_eq!(app.cursor, Pos { x: 0, y: 0 });
        app.move_cursor(1000, 1000);
        assert_eq!(app.cursor, Pos { x: 59, y: 29 });
    }

    #[test]
    fn r_makes_a_new_world() {
        let mut app = App::new(1, false);
        press(&mut app, KeyCode::Char('r'));
        assert_ne!(app.map.seed, 1);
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
