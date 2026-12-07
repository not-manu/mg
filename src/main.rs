mod app;
mod diff;
mod git;
mod highlight;
mod popup;
mod theme;
mod tree;
mod ui;

use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;

use app::App;

fn main() -> Result<()> {
    let mut app = App::new()?;
    let mut terminal = ratatui::init();
    execute!(std::io::stdout(), event::EnableFocusChange)?;
    let result = run(&mut terminal, &mut app);
    execute!(std::io::stdout(), event::DisableFocusChange)?;
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> Result<()> {
    let once = std::env::args().any(|a| a == "--once");
    while !app.quit {
        terminal.draw(|f| ui::draw(f, app))?;
        if once {
            break;
        }
        if !app.highlight.is_pending() || event::poll(Duration::from_millis(10))? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => app.key(key),
                Event::FocusGained => app.refresh(),
                _ => {}
            }
        }
        app.highlight.drain();
    }
    Ok(())
}
