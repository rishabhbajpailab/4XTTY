//! The main map viewport.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;

use crate::app::App;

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
        for row in 0..area.height {
            for col in 0..area.width {
                let (mx, my) = (app.camera.x + col, app.camera.y + row);
                let Some(tile) = app.map.get(mx, my) else {
                    continue;
                };
                let (glyph, mut style) = match tile.resource {
                    Some(_) => ('*', Style::new().fg(Color::LightMagenta)),
                    None => (
                        tile.terrain.glyph(app.ascii),
                        Style::new().fg(tile.terrain.color()),
                    ),
                };
                if (mx, my) == (app.cursor.x, app.cursor.y) {
                    style = style.add_modifier(Modifier::REVERSED | Modifier::BOLD);
                }
                buf[(area.x + col, area.y + row)]
                    .set_char(glyph)
                    .set_style(style);
            }
        }
    }
}
