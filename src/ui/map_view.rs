//! The main map viewport: terrain under fog of war, cities and units.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;

use crate::app::{App, Mode};
use crate::core::game::HUMAN;
use crate::core::map::Pos;

pub struct MapView<'a> {
    app: &'a App,
}

impl<'a> MapView<'a> {
    pub fn new(app: &'a App) -> Self {
        Self { app }
    }
}

impl Widget for MapView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let app = self.app;
        let game = &app.game;
        let path: &[Pos] = match app.selected.and_then(|id| game.unit(id)) {
            Some(u) => &u.path,
            None => &[],
        };
        for row in 0..area.height {
            for col in 0..area.width {
                let p = Pos::new(app.camera.x + col, app.camera.y + row);
                let Some(tile) = game.map.at(p) else { continue };
                if !game.is_explored(p) {
                    continue;
                }
                let visible = game.is_visible(p);
                let owner_color = |owner: u8| {
                    if owner == HUMAN {
                        Color::Cyan
                    } else {
                        Color::Red
                    }
                };

                let (glyph, mut style) =
                    if let Some(u) = game.units_at(p).next().filter(|_| visible) {
                        (
                            u.kind.glyph(),
                            Style::new()
                                .fg(owner_color(u.owner))
                                .add_modifier(Modifier::BOLD),
                        )
                    } else if let Some(c) = game.city_at(p) {
                        let g = if c.capital { '@' } else { 'O' };
                        (
                            g,
                            Style::new()
                                .fg(owner_color(c.owner))
                                .add_modifier(Modifier::BOLD),
                        )
                    } else if path.contains(&p) {
                        ('·', Style::new().fg(Color::White))
                    } else if tile.resource.is_some() {
                        ('*', Style::new().fg(Color::LightMagenta))
                    } else {
                        (
                            tile.terrain.glyph(app.ascii),
                            Style::new().fg(tile.terrain.color()),
                        )
                    };
                if !visible {
                    style = Style::new().fg(Color::DarkGray);
                }
                // Territory: a dark tint behind the tile.
                match game.owner_of(p) {
                    Some(HUMAN) => style = style.bg(Color::Indexed(17)),
                    Some(_) => style = style.bg(Color::Indexed(52)),
                    None => {}
                }
                if p == app.cursor {
                    let m = if app.mode == Mode::Units {
                        Modifier::REVERSED
                    } else {
                        Modifier::REVERSED | Modifier::SLOW_BLINK
                    };
                    style = style.add_modifier(m | Modifier::BOLD);
                }
                let glyph = if glyph == '·' && app.ascii {
                    ':'
                } else {
                    glyph
                };
                buf[(area.x + col, area.y + row)]
                    .set_char(glyph)
                    .set_style(style);
            }
        }
    }
}
