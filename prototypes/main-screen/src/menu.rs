//! The searchable menu: every command with its key, and every file.

use crate::app::{App, Focus};
use crate::model::Place;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    ReadOn,
    NextChange,
    PreviousChange,
    NextFile,
    PreviousFile,
    NextStep,
    PreviousStep,
    List,
    Comment,
    DeleteComment,
    Send,
    Mark,
    UndoMark,
    Follow,
    Quit,
}

pub const COMMANDS: &[(Command, &str, &str)] = &[
    (Command::ReadOn, "Read on: rest of this change, then the next", "Space"),
    (Command::NextChange, "Next change", "n"),
    (Command::PreviousChange, "Previous change", "p"),
    (Command::NextFile, "Next file", "]"),
    (Command::PreviousFile, "Previous file", "["),
    (Command::NextStep, "Next Step", "→"),
    (Command::PreviousStep, "Previous Step", "←"),
    (Command::List, "Steps and files", "Tab"),
    (Command::Comment, "Comment on this line", "c"),
    (Command::DeleteComment, "Delete the unsent comment on this line", "x"),
    (Command::Send, "Send all unsent comments", "s"),
    (Command::Mark, "Mark this file reviewed, or not reviewed", "m"),
    (Command::UndoMark, "Undo the last reviewed mark", "u"),
    (Command::Follow, "Follow the agent as it works", "f"),
    (Command::Quit, "Quit", "q"),
];

#[derive(Clone, PartialEq, Debug)]
pub enum Entry {
    Command(Command, &'static str, &'static str),
    File(Place, String),
}

pub fn entries(app: &App) -> Vec<Entry> {
    let query = app.query.to_lowercase();
    let fits = |text: &str| query.split_whitespace().all(|word| text.to_lowercase().contains(word));
    let mut out: Vec<Entry> =
        COMMANDS.iter().filter(|(_, label, _)| fits(label)).map(|(c, label, key)| Entry::Command(*c, label, key)).collect();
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
    let reading = !matches!(command, Command::Follow | Command::Send | Command::List | Command::Quit);
    if reading {
        app.follow = false;
    }
    match command {
        Command::ReadOn => app.read_on(),
        Command::NextChange => app.change(true),
        Command::PreviousChange => app.change(false),
        Command::NextFile => app.go_file(true),
        Command::PreviousFile => app.go_file(false),
        Command::NextStep => app.go_step(true),
        Command::PreviousStep => app.go_step(false),
        Command::List => app.open_list(),
        Command::Comment => crate::input::start_writing(app),
        Command::DeleteComment => crate::input::delete_comment(app),
        Command::Send => app.send(),
        Command::Mark => app.mark(),
        Command::UndoMark => app.undo_mark(),
        Command::Follow => app.toggle_follow(),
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
            app.map = false;
            app.follow = false;
            app.go(place);
        }
        None => {}
    }
}
