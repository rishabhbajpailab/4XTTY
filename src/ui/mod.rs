//! Rendering. Reads state, never changes it.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

use crate::app::App;

pub fn draw(frame: &mut Frame, _app: &App) {
    let [map_area, side_area] =
        Layout::horizontal([Constraint::Min(20), Constraint::Length(28)]).areas(frame.area());

    let title = Line::from(" 4XTTY ".bold());
    let map = Paragraph::new("The world awaits...")
        .centered()
        .block(Block::bordered().title(title));
    frame.render_widget(map, map_area);

    let help = Paragraph::new(vec![
        Line::from("Turn 1"),
        Line::from(""),
        Line::from("q / Esc  quit".dim()),
    ])
    .block(Block::bordered().title(" Info "));
    frame.render_widget(help, side_area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn draws_title_and_help() {
        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        terminal.draw(|f| draw(f, &App::default())).unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("4XTTY"));
        assert!(text.contains("quit"));
    }
}
