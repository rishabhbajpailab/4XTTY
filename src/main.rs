//! 4XTTY: a terminal 4X game.

mod app;
mod ui;

use std::io;

fn main() -> io::Result<()> {
    // `ratatui::init` enters the alternate screen, enables raw mode and
    // installs a panic hook that restores the terminal before printing.
    let mut terminal = ratatui::init();
    let result = app::App::default().run(&mut terminal);
    ratatui::restore();
    result
}
