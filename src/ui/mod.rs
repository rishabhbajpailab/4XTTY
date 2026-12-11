//! Rendering. Reads game state; only the camera position is adjusted here,
//! because it depends on the size of the pane.

mod map_view;
mod minimap;

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};

use crate::app::{App, Mode};
use map_view::MapView;
use minimap::Minimap;

pub const SIDE_WIDTH: u16 = 26;
const LOG_LINES: u16 = 2;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let [left, side_area] =
        Layout::horizontal([Constraint::Min(10), Constraint::Length(SIDE_WIDTH)])
            .areas(frame.area());
    let [map_area, log_area] =
        Layout::vertical([Constraint::Min(3), Constraint::Length(LOG_LINES + 2)]).areas(left);

    let mode = match app.mode {
        Mode::Units => "",
        Mode::Look => "LOOK ",
        Mode::Goto => "GOTO ",
    };
    let title = Line::from(vec![
        " 4XTTY ".bold(),
        format!("turn {} ", app.game.turn).into(),
        mode.black().on_yellow(),
    ]);
    let map_block = Block::bordered().title(title);
    let inner = map_block.inner(map_area);
    frame.render_widget(map_block, map_area);
    app.follow_cursor(inner.width, inner.height);
    frame.render_widget(MapView::new(app), inner);

    draw_log(frame, app, log_area);
    draw_side(frame, app, side_area);
    if app.show_help {
        draw_help(frame);
    }
}

fn draw_log(frame: &mut Frame, app: &App, area: Rect) {
    let mut lines: Vec<Line> = app
        .game
        .log
        .iter()
        .rev()
        .take(LOG_LINES as usize)
        .rev()
        .map(|l| Line::from(l.as_str()))
        .collect();
    if let Some(status) = &app.status {
        if !lines.is_empty() && lines.len() as u16 >= LOG_LINES {
            lines.remove(0);
        }
        lines.push(Line::from(status.as_str().light_red()));
    }
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(" Log ")),
        area,
    );
}

fn draw_side(frame: &mut Frame, app: &App, area: Rect) {
    let mini_h = (app.game.map.height / 3 + 2).min(area.height / 3);
    let [info_area, mini_area, hint_area] = Layout::vertical([
        Constraint::Min(6),
        Constraint::Length(mini_h),
        Constraint::Length(1),
    ])
    .areas(area);

    let game = &app.game;
    let mut lines = Vec::new();

    match app.selected.and_then(|id| game.unit(id)) {
        Some(u) => {
            lines.push(Line::from(vec![
                Span::styled(u.kind.name(), Style::new().fg(Color::Cyan).bold()),
                format!("  moves {}/{}", u.moves_left, u.kind.moves()).into(),
            ]));
            let hint = match u.kind {
                crate::core::unit::UnitKind::Settler => "f found  g goto  s skip",
                _ => "g goto  s skip",
            };
            lines.push(Line::from(hint.dim()));
        }
        None => {
            lines.push(Line::from("All units have orders".dim()));
            lines.push(Line::from("Enter/e: end turn".yellow()));
        }
    }
    lines.push(Line::from(""));

    let p = app.cursor;
    if let Some(city) = game.city_at(p) {
        let surplus = city.food_surplus(&game.map);
        let prod = city.yields(&game.map).prod;
        lines.push(Line::from(vec![
            Span::styled(city.name.clone(), Style::new().fg(Color::Cyan).bold()),
            format!("  size {}", city.size).into(),
        ]));
        lines.push(Line::from(format!(
            "Food {}/{} ({:+})",
            city.food,
            city.growth_threshold(),
            surplus
        )));
        lines.push(Line::from(format!(
            "{} {}/{} (+{})",
            city.producing.name(),
            city.prod,
            city.producing.cost(),
            prod
        )));
        lines.push(Line::from("p change build".dim()));
        lines.push(Line::from(""));
    }

    if game.is_explored(p) {
        if let Some(tile) = game.map.at(p) {
            let y = tile.yields();
            let mut name = vec![Span::styled(
                tile.terrain.name(),
                Style::new().fg(tile.terrain.color()).bold(),
            )];
            if let Some(r) = tile.resource {
                name.push(format!(" + {}", r.name()).into());
            }
            lines.push(Line::from(name));
            lines.push(Line::from(format!(
                "F{} P{} G{}  {}",
                y.food,
                y.prod,
                y.gold,
                match tile.terrain.move_cost() {
                    Some(c) => format!("move {c}"),
                    None => "no entry".to_string(),
                }
            )));
            let here: Vec<&str> = game.units_at(p).map(|u| u.kind.name()).collect();
            if !here.is_empty() {
                lines.push(Line::from(here.join(", ").dim()));
            }
        }
    } else {
        lines.push(Line::from("Unexplored".dim()));
    }

    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(Block::bordered().title(" Info ")),
        info_area,
    );

    let mini_block = Block::bordered().title(" Map ");
    let mini_inner = mini_block.inner(mini_area);
    frame.render_widget(mini_block, mini_area);
    frame.render_widget(Minimap::new(app), mini_inner);

    frame.render_widget(
        Paragraph::new(format!(" ? keys  q quit  seed {}", game.map.seed).dim()),
        hint_area,
    );
}

const HELP: &[(&str, &str)] = &[
    ("hjkl / arrows", "move unit or cursor"),
    ("y u b n", "move diagonally"),
    ("HJKL", "move cursor 5 tiles"),
    ("f", "found city (Settler)"),
    ("g", "goto: pick tile, Enter"),
    ("s / space", "skip unit this turn"),
    ("Tab", "next unit"),
    ("x", "look mode on/off"),
    ("Enter (look)", "select unit under cursor"),
    ("p", "change city build"),
    ("e", "end turn"),
    ("N", "new game"),
    ("q", "quit"),
];

fn draw_help(frame: &mut Frame) {
    let w = 46.min(frame.area().width);
    let h = (HELP.len() as u16 + 3).min(frame.area().height);
    let [area] = Layout::horizontal([Constraint::Length(w)])
        .flex(Flex::Center)
        .areas(frame.area());
    let [area] = Layout::vertical([Constraint::Length(h)])
        .flex(Flex::Center)
        .areas(area);
    let mut lines: Vec<Line> = HELP
        .iter()
        .map(|(k, v)| Line::from(vec![format!("{k:<15}").yellow(), (*v).into()]))
        .collect();
    lines.push(Line::from("any key to close".dim()));
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(" Keys ")),
        area,
    );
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
    fn draws_map_panel_and_log_at_80x24() {
        let mut app = App::new(42, false);
        let text = render(&mut app, 80, 24);
        assert!(text.contains("4XTTY"));
        assert!(text.contains("turn 1"));
        assert!(text.contains("Settler"));
        assert!(text.contains("found a city"));
        assert!(text.contains('S'), "settler glyph on map");
    }

    #[test]
    fn help_overlay_renders() {
        let mut app = App::new(42, false);
        app.show_help = true;
        let text = render(&mut app, 80, 24);
        assert!(text.contains("end turn"));
    }

    #[test]
    fn tiny_terminal_does_not_panic() {
        let mut app = App::new(5, true);
        app.show_help = true;
        for (w, h) in [(1, 1), (10, 5), (30, 8), (200, 60)] {
            render(&mut app, w, h);
        }
    }
}
