//! Throwaway prototype of the main screen: made-up data, real keys.

mod app;
mod config;
mod doc;
mod geometry;
mod highlight;
mod input;
mod looks;
mod menu;
mod model;
mod movement;
mod overview;
mod panel;
mod samples;
mod shot;
#[cfg(test)]
mod tests;
mod text;
mod view;
mod view_overview;
mod view_panel;
mod view_reader;
mod view_windows;

use app::App;
use ratatui::crossterm::event::{self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event, KeyEventKind};
use ratatui::crossterm::execute;
use std::io::{Result, stdout};
use std::time::Duration;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--shot") {
        return shot::run(&args[1..]);
    }
    let mut terminal = ratatui::init();
    let _ = execute!(stdout(), EnableMouseCapture, EnableBracketedPaste);
    let result = play(&mut terminal);
    let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
    result
}

fn play(terminal: &mut ratatui::DefaultTerminal) -> Result<()> {
    let size = terminal.size()?;
    let mut app = App::new((size.width, size.height));
    let mut hits = view::Hits::new();
    let mut stale = true;
    while !app.quit {
        if stale {
            terminal.draw(|frame| {
                app.size = (frame.area().width, frame.area().height);
                hits = view::draw(&app, frame.buffer_mut());
            })?;
        }
        stale = app.tick();
        // Take everything already waiting before drawing once.
        let mut wait = Duration::from_millis(100);
        while !stale && event::poll(wait)? || stale && event::poll(Duration::ZERO)? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => input::key(&mut app, key),
                Event::Mouse(mouse) => input::mouse(&mut app, mouse, &hits),
                Event::Paste(text) => input::paste(&mut app, &text),
                Event::Resize(w, h) => app.size = (w, h),
                _ => {}
            }
            stale = true;
            wait = Duration::ZERO;
            if app.quit {
                break;
            }
        }
    }
    Ok(())
}
