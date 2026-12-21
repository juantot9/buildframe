//! The searchable menu: every command with its key, and every file.

use crate::app::{App, Ask, Focus, Tab};
use crate::config::Setting;
use crate::worker::Source;
use crate::{overview, panel};
use buildframe_core::Place;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    ReadOn,
    ReadBack,
    NextChange,
    PreviousChange,
    NextFile,
    PreviousFile,
    NextStep,
    PreviousStep,
    Files,
    Find,
    Comments,
    Overview,
    Settings,
    SideBySide,
    Comment,
    DeleteComment,
    Send,
    Mark,
    UndoMark,
    Follow,
    Edit,
    Quit,
}

pub const COMMANDS: &[(Command, &str, &str)] = &[
    (Command::ReadOn, "Read on: rest of this change, then the next", "Space"),
    (Command::ReadBack, "Read back: the same way, backwards", "Shift+Space, b"),
    (Command::NextChange, "Next change", "n"),
    (Command::PreviousChange, "Previous change", "p"),
    (Command::NextFile, "Next file", "]"),
    (Command::PreviousFile, "Previous file", "["),
    (Command::NextStep, "Next Step", "→ l"),
    (Command::PreviousStep, "Previous Step", "← h"),
    (Command::Files, "Steps and files", "Tab"),
    (Command::Find, "Find a file in any Step", "/"),
    (Command::Comments, "My comments and their answers", "v"),
    (Command::Overview, "Overview: everything this session changed", "o"),
    (Command::Settings, "Settings: views, spacing, themes", ","),
    (Command::SideBySide, "Switch between inline and side by side", "d"),
    (Command::Comment, "Comment on this line", "c"),
    (Command::DeleteComment, "Delete the unsent comment on this line", "x"),
    (Command::Send, "Send all unsent comments", "s"),
    (Command::Mark, "Mark this file reviewed, or not reviewed", "m"),
    (Command::UndoMark, "Undo the last reviewed mark", "u"),
    (Command::Follow, "Follow the agent as it works", "f"),
    (Command::Edit, "Open this line in your editor", "e"),
    (Command::Quit, "Quit", "q"),
];

#[derive(Clone, PartialEq, Debug)]
pub enum Entry {
    Command(Command, &'static str, &'static str),
    File(Place, String),
    Show(Source, String, &'static str),
}

pub fn entries(app: &App) -> Vec<Entry> {
    let query = app.query.to_lowercase();
    let fits = |text: &str| query.split_whitespace().all(|word| text.to_lowercase().contains(word));
    let mut out: Vec<Entry> = COMMANDS
        .iter()
        .filter(|(_, label, _)| fits(label))
        .map(|(c, label, key)| Entry::Command(*c, label, key))
        .collect();
    for info in &app.sessions {
        let title = if info.title.is_empty() { "no message yet" } else { &info.title };
        let label = format!("Session: {title}");
        if info.id != app.session.id && fits(&label) {
            out.push(Entry::Show(Source::Session(info.id.clone()), label, if info.open { "open" } else { "closed" }));
        }
    }
    if !app.is_git() && fits("Git changes not committed yet") {
        out.push(Entry::Show(Source::Git, "Git changes not committed yet".into(), ""));
    }
    if !query.is_empty() {
        for (step, s) in app.session.steps.iter().enumerate().rev() {
            for (file, f) in s.files.iter().enumerate().filter(|(_, f)| fits(&f.path)) {
                out.push(Entry::File(Place::start(step, file), f.path.clone()));
            }
        }
    }
    out
}

pub fn run(app: &mut App, command: Command) {
    let reading = !matches!(
        command,
        Command::Follow | Command::Send | Command::Settings | Command::SideBySide | Command::Edit | Command::Quit
    );
    if reading {
        app.follow = false;
    }
    match command {
        Command::ReadOn => app.read_on(),
        Command::ReadBack => app.read_back(),
        Command::NextChange => app.change(true),
        Command::PreviousChange => app.change(false),
        Command::NextFile => app.go_file(true),
        Command::PreviousFile => app.go_file(false),
        Command::NextStep => app.go_step(true),
        Command::PreviousStep => app.go_step(false),
        Command::Files => panel::open(app, Tab::Files),
        Command::Find => {
            panel::open(app, Tab::Files);
            app.filtering = true;
        }
        Command::Comments => panel::open(app, Tab::Comments),
        Command::Overview => overview::open(app),
        Command::Settings => app.focus = Focus::Settings,
        Command::SideBySide => {
            let split = app.geometry().split;
            let wanted = if split { "inline" } else { "side by side" };
            app.config.choose(Setting::Diff, wanted);
            app.keep_settings();
            if app.geometry().split == split {
                app.notice = Some("This pane is too narrow for side by side.".into());
            }
        }
        Command::Comment => crate::input::start_writing(app),
        Command::DeleteComment => crate::input::delete_comment(app),
        Command::Send => app.send(),
        Command::Mark => app.mark(),
        Command::UndoMark => app.undo_mark(),
        Command::Follow => app.toggle_follow(),
        Command::Edit => app.open_editor(),
        Command::Quit => app.quit = true,
    }
}

pub fn choose(app: &mut App) {
    let chosen = entries(app).get(app.menu_at).cloned();
    app.focus = Focus::Reader;
    app.query.clear();
    match chosen {
        Some(Entry::Command(command, ..)) => run(app, command),
        Some(Entry::File(place, _)) => {
            app.follow = false;
            app.go(place);
        }
        Some(Entry::Show(source, ..)) => app.ask = Some(Ask::Show(source)),
        None => {}
    }
}
