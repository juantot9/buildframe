//! The searchable menu: every command with its key, and every file.

use crate::app::{App, Ask, Focus, Picking, Tab};
use crate::config::Setting;
use crate::worker::Source;
use crate::{overview, panel};
use buildframe_core::{Commit, Place, SessionInfo};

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
    Search,
    Fresh,
    AllSeen,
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
    Commits,
    Sessions,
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
    (Command::Search, "Find words in the code of any Step", "Ctrl+F"),
    (Command::Fresh, "What is new since you last looked", "w"),
    (Command::AllSeen, "Take everything as looked at", ""),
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
    (Command::Commits, "Review a commit, or a range of them", "r"),
    (Command::Sessions, "Sessions: switch, pin or delete", ""),
    (Command::Quit, "Quit", "q"),
];

#[derive(Clone, PartialEq, Debug)]
pub enum Entry {
    Command(Command, &'static str, &'static str),
    File(Place, String),
    Show(Source, String, &'static str),
    /// Its place in the list being picked from.
    Commit(usize),
    Send(String, String),
    /// Its place in the list of sessions.
    Session(usize),
    Line(Place),
}

pub fn entries(app: &App) -> Vec<Entry> {
    let query = app.query.to_lowercase();
    let fits = |text: &str| query.split_whitespace().all(|word| text.to_lowercase().contains(word));
    let title = |info: &SessionInfo| if info.title.is_empty() { "no message yet".into() } else { info.title.clone() };
    match &app.picking {
        Picking::Everything => {}
        Picking::Lines => return app.search.iter().flat_map(|s| &s.found).map(|p| Entry::Line(*p)).collect(),
        Picking::Commits(list, _) => {
            let shown = |c: &Commit| fits(&format!("{} {} {}", c.title, c.author, c.id));
            return (0..list.len()).filter(|at| shown(&list[*at])).map(Entry::Commit).collect();
        }
        Picking::Sessions => {
            let found = |s: &SessionInfo| fits(&format!("{} {}", title(s), s.harness));
            return (0..app.sessions.len()).filter(|at| found(&app.sessions[*at])).map(Entry::Session).collect();
        }
        Picking::Target => {
            let all = app.targets().into_iter().map(|s| (s.id.clone(), title(s)));
            return all.filter(|(_, title)| fits(title)).map(|(id, title)| Entry::Send(id, title)).collect();
        }
    }
    let mut out: Vec<Entry> = COMMANDS
        .iter()
        .filter(|(_, label, _)| fits(label))
        .map(|(c, label, key)| Entry::Command(*c, label, key))
        .collect();
    for info in &app.sessions {
        let label = format!("Session: {}", title(info));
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
        Command::Follow
            | Command::Send
            | Command::Settings
            | Command::SideBySide
            | Command::Edit
            | Command::Commits
            | Command::Sessions
            | Command::Quit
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
        Command::Search => crate::search::open(app),
        Command::Fresh => app.go_fresh(),
        Command::AllSeen => app.all_looked_at(),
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
        Command::Commits => pick_commit(app),
        Command::Sessions => open(app, Picking::Sessions),
        Command::Quit => app.quit = true,
    }
}

fn pick_commit(app: &mut App) {
    let list = app.project.as_ref().map(|p| p.commits()).unwrap_or_default();
    if list.is_empty() {
        app.notice = Some("This repository has no commits yet.".into());
        return;
    }
    open(app, Picking::Commits(list, None));
}

pub fn open(app: &mut App, picking: Picking) {
    app.focus = Focus::Menu;
    app.picking = picking;
    // What was said about the page would hide the keys of this window.
    app.notice = None;
    app.query.clear();
    app.menu_at = 0;
}

/// Starts a range at the chosen commit, or stops choosing one.
pub fn start_range(app: &mut App) {
    let Some(Entry::Commit(at)) = entries(app).get(app.menu_at).cloned() else { return };
    if let Picking::Commits(_, from) = &mut app.picking {
        *from = if from.is_some() { None } else { Some(at) };
    }
}

/// A range that holds both commits, whichever was chosen first.
pub(crate) fn range(list: &[Commit], a: usize, b: usize) -> String {
    let (newest, oldest) = (&list[a.min(b)], &list[a.max(b)]);
    if a == b { newest.id.clone() } else { format!("{}^..{}", oldest.id, newest.id) }
}

pub fn choose(app: &mut App) {
    let chosen = entries(app).get(app.menu_at).cloned();
    let picking = std::mem::replace(&mut app.picking, Picking::Everything);
    app.focus = Focus::Reader;
    app.query.clear();
    match chosen {
        Some(Entry::Command(command, ..)) => run(app, command),
        Some(Entry::File(place, _) | Entry::Line(place)) => {
            app.follow = false;
            app.go(place);
        }
        Some(Entry::Show(source, ..)) => app.ask = Some(Ask::Show(source)),
        Some(Entry::Commit(at)) => {
            if let Picking::Commits(list, from) = picking {
                app.ask = Some(Ask::Show(Source::Commits(range(&list, from.unwrap_or(at), at))));
            }
        }
        Some(Entry::Send(id, _)) => app.send_to(&id),
        Some(Entry::Session(at)) => {
            if let Some(info) = app.sessions.get(at) {
                app.ask = Some(Ask::Show(Source::Session(info.id.clone())));
            }
        }
        None => app.search = None,
    }
}

/// The session under the cursor in the Sessions list.
fn chosen_session(app: &App) -> Option<SessionInfo> {
    match entries(app).get(app.menu_at) {
        Some(Entry::Session(at)) => app.sessions.get(*at).cloned(),
        _ => None,
    }
}

pub fn pin(app: &mut App) {
    let Some(info) = chosen_session(app) else { return };
    let pinned = !info.pinned;
    app.save(|project, _| project.pin(&info.id, pinned));
    if let Some(known) = app.sessions.iter_mut().find(|s| s.id == info.id) {
        known.pinned = pinned;
    }
}

/// Deleting cannot be undone, so it takes the same key twice within a few seconds.
pub fn delete(app: &mut App) {
    let Some(info) = chosen_session(app) else { return };
    let asked = app.deleting.take().is_some_and(|(id, at)| id == info.id && app.since(at).as_secs() < 5);
    if info.open {
        app.notice =
            Some("This session is still being recorded. End it in the agent, or run /buildframe off, first.".into());
        return;
    }
    if !asked {
        app.deleting = Some((info.id, app.now()));
        return;
    }
    let mut done = true;
    app.save(|project, _| project.delete(&info.id).inspect_err(|_| done = false));
    if done {
        app.sessions.retain(|s| s.id != info.id);
        app.menu_at = app.menu_at.min(app.sessions.len().saturating_sub(1));
        if app.session.id == info.id {
            app.focus = Focus::Reader;
            app.picking = Picking::Everything;
            app.ask = Some(Ask::Show(Source::Latest));
        }
    }
}
