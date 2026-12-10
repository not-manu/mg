mod app;
mod avatar;
mod ci;
mod diff;
mod git;
mod graph;
mod highlight;
mod popup;
mod search;
mod theme;
mod tree;
mod ui;

use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::style::Print;
use crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};

use app::App;

const MOUSE_ON: &str = "\x1b[?1000h\x1b[?1006h";
const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1000l";

fn main() -> Result<()> {
    let mut app = App::new()?;
    let mut terminal = ratatui::init();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(std::io::stdout(), event::DisableFocusChange, Print(MOUSE_OFF));
        hook(info);
    }));
    execute!(std::io::stdout(), event::EnableFocusChange, Print(MOUSE_ON))?;
    let result = run(&mut terminal, &mut app);
    execute!(std::io::stdout(), event::DisableFocusChange, Print(MOUSE_OFF))?;
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> Result<()> {
    let once = std::env::args().any(|a| a == "--once");
    while !app.quit {
        app.flush();
        execute!(std::io::stdout(), BeginSynchronizedUpdate)?;
        terminal.draw(|f| ui::draw(f, app))?;
        execute!(std::io::stdout(), EndSynchronizedUpdate)?;
        if once {
            break;
        }
        let background = app.job.is_some() || app.pushing.is_some() || app.stats_pending() || app.clean() || app.ci.busy() || app.index_busy() || app.search_pending();
        let busy = app.highlight.is_pending() || app.avatars.is_pending() || background;
        let mut ready = !busy || event::poll(Duration::from_millis(if background { 80 } else { 10 }))?;
        while ready && !app.quit {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => app.key(key),
                Event::Mouse(mouse) => app.mouse(mouse),
                Event::FocusGained => app.refresh(),
                _ => {}
            }
            ready = event::poll(Duration::ZERO)?;
        }
        app.highlight.drain();
        app.avatars.drain();
        app.avatars.transmit(&mut std::io::stdout())?;
        app.poll_job();
    }
    Ok(())
}
