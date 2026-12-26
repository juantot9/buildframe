//! Starts the app in the terminal, and ends it.

use crate::app::App;
use crate::screen::{self, Screen};
use crate::view::Hits;
use crate::worker::{Source, Worker};
use crate::{colours, files, input, resume};
use buildframe_core::Project;
use opentui::AppOptions;
use opentui::input::{KeyEvent, MouseEvent, MouseEventKind};
use opentui::native::MouseTracking;
use opentui::style::Color;
use opentui::theme::Theme;

/// OpenTUI's own theme, from ours: the terminal keeps drawing its background, transparency included.
pub fn theme(t: &crate::looks::Theme) -> Theme {
    let (selection_bg, selection_fg) =
        if t.bare() { (Color::DEFAULT_FOREGROUND, Color::DEFAULT_BACKGROUND) } else { (t.p.mark, t.p.on_mark) };
    Theme { background: Color::TRANSPARENT, selection_bg, selection_fg, ..Theme::terminal() }
}

/// OpenTUI's settings. Tests use them too.
pub fn options() -> AppOptions {
    let mut options = AppOptions::default().with_theme(Theme::terminal());
    options.palette_size = colours::ASKED;
    options.max_fps = 120;
    options.host.terminal.mouse = MouseTracking::Buttons;
    // Tab is one of our keys, and selecting words in a comment must not replace what was copied.
    options.tab_focus = false;
    options.copy_on_select = false;
    options.capture_stderr = true;
    options
}

pub fn run(source: Source) -> Result<(), String> {
    let token = resume::take_token();
    let folder = std::env::current_dir().map_err(|why| why.to_string())?;
    let home = buildframe_core::home();
    // Before touching the screen, so a plain sentence is what the user sees.
    let project = Project::open(&folder, &home).map_err(|why| why.to_string())?;
    if let Source::Commits(name) = &source {
        project.find_commits(name).map_err(|why| why.to_string())?;
    }
    let unusable = |why: opentui::Error| format!("The terminal could not be used: {why}");
    let ui = opentui::App::new(options()).map_err(unusable)?;
    ui.set_program_resume_token(token.unwrap_or_default());
    let mut app = App::new(ui.size());
    app.ui = Some(ui.clone());
    app.terminal = ui.palette().and_then(|palette| colours::Terminal::of(&palette));
    app.memo.turn_on();
    app.colour = std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
    app.config = files::read_settings();
    app.mine.read();
    app.project = Some(project);
    let worker = Worker::start(folder, home, source.clone(), app.config.keep_days(), screen::teller(ui.proxy()));
    let screen = Screen::start(&ui, app, Some(worker));
    screen.borrow_mut().asked = source;
    let ended = ui.run().map_err(unusable);
    let mut screen = screen.borrow_mut();
    screen.app.save_typed();
    screen.failed.take().map_or(ended, Err)
}

/// The mouse, the same way.
pub fn on_mouse(app: &mut App, event: MouseEvent, hits: &Hits) {
    // Selecting comes in many small moves and changes no row.
    if matches!(event.kind, MouseEventKind::Drag(_)) {
        return input::mouse(app, event, hits);
    }
    let in_front = app.in_front();
    input::mouse(app, event, hits);
    app.memo.forget();
    app.moved_past(in_front);
}

/// One key as the screen takes it: the page eases from where it was, and its kept rows go with the change.
pub fn on_key(app: &mut App, key: KeyEvent) {
    let (before, in_front) = (app.before(), app.in_front());
    input::key(app, key);
    app.memo.forget();
    app.moved_past(in_front);
    app.glide_from(before);
}
