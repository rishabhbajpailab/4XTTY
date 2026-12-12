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
use crate::core::game::{HUMAN, MAX_TURNS, Outcome};
use crate::core::tech::TECHS;
use crate::core::unit::UnitKind;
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
    let game = &app.game;
    let me = game.human();
    let research = match me.researching() {
        Some(t) => format!(
            "{} {}/{} ",
            t.name,
            me.science,
            crate::core::tech::cost(me.techs)
        ),
        None => "all techs known ".into(),
    };
    let title = Line::from(vec![
        " 4XTTY ".bold(),
        format!("T{}/{} ", game.turn, MAX_TURNS).into(),
        format!("${}({:+}) ", me.gold, game.gold_per_turn(HUMAN)).yellow(),
        research.light_blue(),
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
    if app.show_tech {
        draw_tech(frame, app);
    }
    if app.show_log {
        draw_log_overlay(frame, app, 20, " Log ", "any key to close");
    }
    if app.welcome {
        draw_welcome(frame, app);
    }
    if app.show_scores || app.game.outcome.is_some() {
        draw_scores(frame, app);
    }
    if app.no_color {
        strip_colors(frame);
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
                format!("  mv {}/{}", u.moves_left, u.kind.moves()).into(),
            ]));
            lines.push(Line::from(format!(
                "HP {}/10  str {}",
                u.hp,
                u.kind.strength()
            )));
            let hint = match u.kind {
                UnitKind::Settler => "f found  g goto  s skip",
                UnitKind::Worker => "i improve  g goto  s skip",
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
    if let Some(city) = game.city_at(p).filter(|c| c.owner != HUMAN) {
        let owner = &game.players[city.owner as usize].name;
        lines.push(Line::from(vec![
            Span::styled(city.name.clone(), Style::new().fg(Color::Red).bold()),
            format!("  size {}", city.size).into(),
        ]));
        lines.push(Line::from(format!("Held by {owner}").dim()));
        lines.push(Line::from(""));
    }
    if let Some(city) = game.city_at(p).filter(|c| c.owner == HUMAN) {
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
        if !city.buildings.is_empty() {
            let names: Vec<&str> = city.buildings.iter().map(|b| b.name()).collect();
            lines.push(Line::from(names.join(" ").dim()));
        }
        lines.push(Line::from(
            format!("p change  B buy ${}", game.buy_cost(city)).dim(),
        ));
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
            if tile.improved {
                lines.push(Line::from("Improved".dim()));
            }
            if let Some(o) = game.owner_of(p) {
                lines.push(Line::from(
                    format!("Territory: {}", game.players[o as usize].name).dim(),
                ));
            }
            if game.is_visible(p) {
                let here: Vec<String> = game
                    .units_at(p)
                    .map(|u| {
                        let tag = if u.owner == HUMAN { "" } else { "enemy " };
                        format!("{tag}{} {}hp", u.kind.name(), u.hp)
                    })
                    .collect();
                if !here.is_empty() {
                    lines.push(Line::from(here.join(", ").dim()));
                }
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
    ("i", "improve tile (Worker)"),
    ("move into enemy", "attack / capture city"),
    ("g", "goto: pick tile, Enter"),
    ("s / space", "skip unit this turn"),
    ("Tab", "next unit"),
    ("x", "look mode on/off"),
    ("Enter (look)", "select unit under cursor"),
    ("p", "change city build"),
    ("B", "buy city build with gold"),
    ("t", "tech track"),
    ("v", "scores and victory"),
    ("m", "message log"),
    ("e", "end turn"),
    ("N", "new game"),
    ("q", "quit"),
];

fn centered(frame: &Frame, w: u16, h: u16) -> Rect {
    let [area] = Layout::horizontal([Constraint::Length(w.min(frame.area().width))])
        .flex(Flex::Center)
        .areas(frame.area());
    let [area] = Layout::vertical([Constraint::Length(h.min(frame.area().height))])
        .flex(Flex::Center)
        .areas(area);
    area
}

fn draw_tech(frame: &mut Frame, app: &App) {
    let me = app.game.human();
    let mut lines: Vec<Line> = TECHS
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let (mark, style) = if i < me.techs {
                ("+", Style::new().fg(Color::Green))
            } else if i == me.techs {
                (">", Style::new().fg(Color::LightBlue).bold())
            } else {
                (" ", Style::new().dim())
            };
            Line::from(vec![
                Span::styled(format!("{mark} {:<17}", t.name), style),
                Span::styled(t.unlock.describe(), style),
            ])
        })
        .collect();
    lines.push(Line::from(
        format!(
            "+{} science/turn. Any key to close",
            app.game.science_per_turn(HUMAN)
        )
        .dim(),
    ));
    let area = centered(frame, 50, lines.len() as u16 + 2);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(" Tech ")),
        area,
    );
}

/// Remove every colour, keeping bold/reverse so the cursor still shows.
fn strip_colors(frame: &mut Frame) {
    for cell in frame.buffer_mut().content.iter_mut() {
        cell.fg = Color::Reset;
        cell.bg = Color::Reset;
    }
}

fn draw_log_overlay(frame: &mut Frame, app: &App, n: usize, title: &str, footer: &str) {
    let mut lines: Vec<Line> = app
        .game
        .log
        .iter()
        .rev()
        .take(n)
        .rev()
        .map(|l| Line::from(l.as_str()))
        .collect();
    if lines.is_empty() {
        lines.push(Line::from("Nothing yet".dim()));
    }
    lines.push(Line::from(footer.dim()));
    let area = centered(frame, 64, lines.len() as u16 + 2);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(Block::bordered().title(title.to_string())),
        area,
    );
}

/// Shown when resuming a saved game: where you are and what happened.
fn draw_welcome(frame: &mut Frame, app: &App) {
    let game = &app.game;
    let me = game.human();
    let cities = game.cities.iter().filter(|c| c.owner == HUMAN).count();
    let research = me
        .researching()
        .map(|t| format!("researching {}", t.name))
        .unwrap_or_else(|| "all techs known".into());
    let mut lines = vec![
        Line::from(format!("Turn {} of {}", game.turn, MAX_TURNS).bold()),
        Line::from(format!(
            "{cities} {}, {} gold ({:+}/turn), {research}",
            if cities == 1 { "city" } else { "cities" },
            me.gold,
            game.gold_per_turn(HUMAN)
        )),
        Line::from(""),
        Line::from("Recent events:".dim()),
    ];
    lines.extend(
        game.log
            .iter()
            .rev()
            .take(6)
            .rev()
            .map(|l| Line::from(l.as_str())),
    );
    lines.push(Line::from(""));
    lines.push(Line::from("any key to continue".dim()));
    let area = centered(frame, 64, lines.len() as u16 + 2);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(Block::bordered().title(" Welcome back ")),
        area,
    );
}

fn draw_scores(frame: &mut Frame, app: &App) {
    let game = &app.game;
    let mut lines = Vec::new();
    match &game.outcome {
        Some(Outcome::Won(why)) => {
            lines.push(Line::from("VICTORY".green().bold()));
            lines.push(Line::from(why.as_str()));
        }
        Some(Outcome::Lost(why)) => {
            lines.push(Line::from("DEFEAT".light_red().bold()));
            lines.push(Line::from(why.as_str()));
        }
        None => lines.push(Line::from(format!(
            "Turn {} of {}. Conquer every rival capital, or",
            game.turn, MAX_TURNS
        ))),
    }
    if game.outcome.is_none() {
        lines.push(Line::from("have the top score when time runs out."));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(
        format!(
            "{:<12}{:>7}{:>6}{:>6}{:>7}",
            "", "cities", "pop", "tech", "score"
        )
        .dim(),
    ));
    let mut scores = game.scores();
    scores.sort_by_key(|s| std::cmp::Reverse(s.total));
    for s in scores {
        let p = &game.players[s.owner as usize];
        let known = s.owner == HUMAN || p.met || game.outcome.is_some();
        let name = if known { p.name.as_str() } else { "(unmet)" };
        let row = format!(
            "{name:<12}{:>7}{:>6}{:>6}{:>7}",
            s.cities, s.population, s.techs, s.total
        );
        let style = if s.owner == HUMAN {
            Style::new().fg(Color::Cyan).bold()
        } else if p.eliminated {
            Style::new().dim().crossed_out()
        } else {
            Style::new()
        };
        lines.push(Line::from(Span::styled(row, style)));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(if game.outcome.is_some() {
        "N new game   q quit".yellow()
    } else {
        "any key to close".dim()
    }));
    let area = centered(frame, 44, lines.len() as u16 + 2);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(" Scores ")),
        area,
    );
}

fn draw_help(frame: &mut Frame) {
    let area = centered(frame, 46, HELP.len() as u16 + 3);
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
        let mut app = App::new(42, false, 2);
        let text = render(&mut app, 80, 24);
        assert!(text.contains("4XTTY"));
        assert!(text.contains("T1/150"));
        assert!(text.contains("$10"));
        assert!(text.contains("Settler"));
        assert!(text.contains("found a city"));
        assert!(text.contains('S'), "settler glyph on map");
    }

    #[test]
    fn tech_overlay_renders() {
        let mut app = App::new(42, false, 2);
        app.show_tech = true;
        let text = render(&mut app, 80, 24);
        assert!(text.contains("Agriculture"));
        assert!(text.contains("Philosophy"));
    }

    #[test]
    fn game_over_screen_renders() {
        let mut app = App::new(42, false, 2);
        app.game.outcome = Some(Outcome::Won("Conquest".into()));
        let text = render(&mut app, 80, 24);
        assert!(text.contains("VICTORY"));
        assert!(text.contains("N new game"));
        app.game.outcome = None;
        app.show_scores = true;
        app.show_log = true;
        app.welcome = true;
        let text = render(&mut app, 80, 24);
        assert!(text.contains("(unmet)"));
    }

    #[test]
    fn welcome_and_log_overlays_render() {
        let mut app = App::new(42, false, 2);
        app.welcome = true;
        let text = render(&mut app, 80, 24);
        assert!(text.contains("Welcome back"));
        assert!(text.contains("Settlers arrive"));
        app.welcome = false;
        app.show_log = true;
        let text = render(&mut app, 80, 24);
        assert!(text.contains(" Log "));
    }

    #[test]
    fn no_color_strips_all_colours() {
        let mut app = App::new(42, false, 2);
        app.no_color = true;
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| draw(f, &mut app)).unwrap();
        assert!(
            terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .all(|c| c.fg == Color::Reset && c.bg == Color::Reset)
        );
    }

    #[test]
    fn help_overlay_renders() {
        let mut app = App::new(42, false, 2);
        app.show_help = true;
        let text = render(&mut app, 80, 24);
        assert!(text.contains("end turn"));
    }

    #[test]
    fn tiny_terminal_does_not_panic() {
        let mut app = App::new(5, true, 2);
        app.show_help = true;
        app.show_tech = true;
        app.show_scores = true;
        for (w, h) in [(1, 1), (10, 5), (30, 8), (200, 60)] {
            render(&mut app, w, h);
        }
    }
}
