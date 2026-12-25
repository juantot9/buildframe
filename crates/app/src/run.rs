//! The terminal and the main loop.

use crate::app::{App, Ask};
use crate::view::Hits;
use crate::worker::{Source, Worker};
use crate::{colours, editor, files, input, view};
use buildframe_core::Project;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event, KeyEvent,
    KeyEventKind, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use std::io::stdout;
use std::sync::atomic::Ordering;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

fn enter() {
    let _ = execute!(stdout(), EnableMouseCapture, EnableBracketedPaste);
    // Lets terminals that can tell Shift+Space from Space do so. Others ignore it.
    let _ = execute!(stdout(), PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES));
}

fn leave() {
    let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
    let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste);
}

pub fn run(source: Source) -> Result<(), String> {
    let folder = std::env::current_dir().map_err(|why| why.to_string())?;
    let home = buildframe_core::home();
    // Before touching the screen, so a plain sentence is what the user sees.
    let project = Project::open(&folder, &home).map_err(|why| why.to_string())?;
    if let Source::Commits(name) = &source {
        project.find_commits(name).map_err(|why| why.to_string())?;
    }
    let mut terminal = ratatui::try_init().map_err(|why| format!("The terminal could not be used: {why}"))?;
    let own = colours::ask();
    enter();
    let mut app = App::new(terminal.size().map_or((80, 24), |s| (s.width, s.height)));
    app.terminal = own;
    app.memo.turn_on();
    app.colour = std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
    app.config = files::read_settings();
    app.mine.read();
    app.project = Some(project);
    let worker = Worker::start(folder, home, source, app.config.keep_days());
    let result = play(&mut terminal, &mut app, &worker);
    app.save_typed();
    leave();
    ratatui::restore();
    result
}

/// One key as the loop takes it: the page eases from where it was, and its kept rows go with the change.
pub fn on_key(app: &mut App, key: KeyEvent) {
    let before = app.before();
    input::key(app, key);
    app.memo.forget();
    app.glide_from(before);
}

/// Takes the newest reading of the session, if it is not older than what this window saved.
fn read_news(app: &mut App, worker: &Worker) -> Result<bool, String> {
    let mut changed = false;
    loop {
        match worker.news.try_recv() {
            Ok(Ok(news)) if news.saves == app.saves => {
                app.sessions = news.sessions;
                app.refresh(news.session);
                changed = true;
            }
            Ok(Ok(_)) => worker.read_again(),
            Ok(Err(why)) => return Err(why.to_string()),
            Err(TryRecvError::Empty) => return Ok(changed),
            Err(TryRecvError::Disconnected) => return Err("BuildFrame stopped reading the session.".into()),
        }
    }
}

fn play(terminal: &mut DefaultTerminal, app: &mut App, worker: &Worker) -> Result<(), String> {
    let mut hits = Hits::new();
    let mut stale = true;
    let said = |why: std::io::Error| why.to_string();
    while !app.quit {
        if stale {
            let draw = terminal.draw(|frame| {
                app.size = (frame.area().width, frame.area().height);
                hits = view::draw(app, frame.buffer_mut());
            });
            draw.map_err(said)?;
        }
        let news = read_news(app, worker)?;
        if news {
            app.memo.forget();
        }
        stale = news | app.tick();
        // A comment saved after a pause in typing is a save too: older readings must wait for it.
        worker.saves.store(app.saves, Ordering::SeqCst);
        let mut wait = Duration::from_millis(if app.glide.is_some() {
            6
        } else if stale {
            0
        } else {
            30
        });
        // Take everything already waiting before drawing once.
        while event::poll(wait).map_err(said)? {
            match event::read().map_err(said)? {
                Event::Key(key) if key.kind != KeyEventKind::Release => on_key(app, key),
                Event::Mouse(mouse) => {
                    input::mouse(app, mouse, &hits);
                    app.memo.forget();
                }
                Event::Paste(text) => {
                    input::paste(app, &text);
                    app.memo.forget();
                }
                Event::Resize(w, h) => {
                    app.size = (w, h);
                    app.memo.forget();
                }
                _ => {}
            }
            worker.saves.store(app.saves, Ordering::SeqCst);
            stale = true;
            wait = Duration::ZERO;
            if app.quit {
                return Ok(());
            }
        }
        if app.ask.is_some() {
            app.memo.forget();
        }
        match app.ask.take() {
            Some(Ask::Show(source)) => {
                app.loaded = false;
                app.session = Default::default();
                worker.show(source);
            }
            Some(Ask::Edit { path, line }) => {
                leave();
                ratatui::restore();
                let root = app.project.as_ref().map(|p| p.root().to_path_buf()).unwrap_or_default();
                app.notice = editor::open(&root.join(path), line).err();
                *terminal = ratatui::try_init().map_err(said)?;
                enter();
            }
            None => {}
        }
    }
    Ok(())
}
