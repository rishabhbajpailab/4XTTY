//! Rendering. Reads game state; only the camera position is adjusted here,
//! because it depends on the size of the pane.

mod map_view;
mod minimap;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use crate::app::App;
use map_view::MapView;
use minimap::Minimap;

pub const SIDE_WIDTH: u16 = 26;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let [map_area, side_area] =
        Layout::horizontal([Constraint::Min(10), Constraint::Length(SIDE_WIDTH)])
            .areas(frame.area());

    let title = Line::from(vec![
        " 4XTTY ".bold(),
        format!("seed {} ", app.map.seed).dim(),
    ]);
    let map_block = Block::bordered().title(title);
    let inner = map_block.inner(map_area);
    frame.render_widget(map_block, map_area);
    app.follow_cursor(inner.width, inner.height);
    frame.render_widget(MapView::new(app), inner);

    draw_side(frame, app, side_area);
}

fn draw_side(frame: &mut Frame, app: &App, area: Rect) {
    let mini_h = (app.map.height / 3 + 2).min(area.height / 2);
    let [info_area, mini_area, keys_area] = Layout::vertical([
        Constraint::Min(8),
        Constraint::Length(mini_h),
        Constraint::Length(5),
    ])
    .areas(area);

    let tile = app.map.get(app.cursor.x, app.cursor.y).copied();
    let mut lines = vec![
        Line::from(format!("Turn {}", app.turn)),
        Line::from(format!("({}, {})", app.cursor.x, app.cursor.y).dim()),
        Line::from(""),
    ];
    if let Some(tile) = tile {
        let y = tile.yields();
        lines.push(Line::from(Span::styled(
            tile.terrain.name(),
            Style::new().fg(tile.terrain.color()).bold(),
        )));
        if let Some(r) = tile.resource {
            lines.push(Line::from(format!("Resource: {}", r.name())));
        }
        lines.push(Line::from(format!(
            "Food {}  Prod {}  Gold {}",
            y.food, y.prod, y.gold
        )));
        lines.push(Line::from(match tile.terrain.move_cost() {
            Some(c) => format!("Move cost {c}"),
            None => "Impassable on foot".to_string(),
        }));
    }
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(" Tile ")),
        info_area,
    );

    let mini_block = Block::bordered().title(" Map ");
    let mini_inner = mini_block.inner(mini_area);
    frame.render_widget(mini_block, mini_area);
    frame.render_widget(Minimap::new(app), mini_inner);

    let keys = Paragraph::new(vec![
        Line::from("hjkl/arrows move".dim()),
        Line::from("HJKL fast  yubn diag".dim()),
        Line::from("r new world  q quit".dim()),
    ])
    .block(Block::bordered().title(" Keys "));
    frame.render_widget(keys, keys_area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn render(app: &mut App, w: u16, h: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| draw(f, app)).unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect()
    }

    #[test]
    fn draws_map_panel_and_keys_at_80x24() {
        let mut app = App::new(5, false);
        let text = render(&mut app, 80, 24);
        assert!(text.contains("4XTTY"));
        assert!(text.contains("seed 5"));
        assert!(text.contains("q quit"));
        assert!(text.contains('~'), "expected some water on screen");
    }

    #[test]
    fn tiny_terminal_does_not_panic() {
        let mut app = App::new(5, true);
        for (w, h) in [(1, 1), (10, 5), (30, 8), (200, 60)] {
            render(&mut app, w, h);
        }
    }
}
