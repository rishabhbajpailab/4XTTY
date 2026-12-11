//! A scaled-down overview of the whole map, with the viewport marked.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

use crate::app::App;
use crate::core::map::{Pos, Terrain};

pub struct Minimap<'a> {
    app: &'a App,
}

impl<'a> Minimap<'a> {
    pub fn new(app: &'a App) -> Self {
        Self { app }
    }
}

impl Widget for Minimap<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let app = self.app;
        let map = &app.game.map;
        if area.width == 0 || area.height == 0 {
            return;
        }
        // Map tiles per minimap cell, rounded up so the whole map fits.
        let sx = map.width.div_ceil(area.width).max(1);
        let sy = map.height.div_ceil(area.height).max(1);
        for row in 0..area.height.min(map.height.div_ceil(sy)) {
            for col in 0..area.width.min(map.width.div_ceil(sx)) {
                let (x0, y0) = (col * sx, row * sy);
                let mut land = 0;
                let mut total = 0;
                for y in y0..(y0 + sy).min(map.height) {
                    for x in x0..(x0 + sx).min(map.width) {
                        if !app.game.is_explored(Pos::new(x, y)) {
                            continue;
                        }
                        total += 1;
                        if map.get(x, y).is_some_and(|t| t.terrain != Terrain::Water) {
                            land += 1;
                        }
                    }
                }
                if total == 0 {
                    continue;
                }
                let terrain = if land * 2 > total {
                    Terrain::Grassland
                } else {
                    Terrain::Water
                };
                let has_cursor =
                    (x0..x0 + sx).contains(&app.cursor.x) && (y0..y0 + sy).contains(&app.cursor.y);
                let mut style = Style::new().fg(terrain.color());
                let glyph = if has_cursor {
                    style = style.add_modifier(Modifier::BOLD | Modifier::REVERSED);
                    '+'
                } else {
                    terrain.glyph(true)
                };
                buf[(area.x + col, area.y + row)]
                    .set_char(glyph)
                    .set_style(style);
            }
        }
    }
}
