//! Coming back after the terminal restarts (OSC 7577, the Program Resume Protocol). The app tells the terminal the
//! command that opens what it shows now; a terminal that knows the protocol, and trusts `bframe`, runs it again.

use crate::worker::Source;
use buildframe_core::Session;

/// Takes the terminal's token out of the environment, so no program we start can speak for us.
/// Call it before the process has a second thread.
pub fn take_token() -> Option<String> {
    let token = std::env::var("OSC7577_TOKEN").ok()?;
    // SAFETY: the caller has started no threads, so nothing reads the environment meanwhile.
    unsafe { std::env::remove_var("OSC7577_TOKEN") };
    Some(token)
}

/// What `bframe` is started with to show this.
pub fn words(source: &Source) -> Vec<&str> {
    match source {
        Source::Latest => vec![],
        Source::Session(id) => vec!["--session", id],
        Source::Git => vec!["--git"],
        Source::Commits(name) => vec![name],
    }
}

/// The other way round. None when it is not something to show.
pub fn source(words: &[&str]) -> Option<Source> {
    match *words {
        [] => Some(Source::Latest),
        ["--git"] => Some(Source::Git),
        ["--session", id] => Some(Source::Session(id.into())),
        [name] if !name.starts_with('-') => Some(Source::Commits(name.into())),
        _ => None,
    }
}

/// The latest session is a different one tomorrow, so the one on screen is named.
pub fn shown(asked: &Source, session: &Session) -> Source {
    match asked {
        Source::Latest | Source::Session(_) if session.harness.is_empty() => Source::Latest,
        Source::Latest | Source::Session(_) => Source::Session(session.id.clone()),
        other => other.clone(),
    }
}

/// Tells the terminal. One that did not ask, by giving a token, hears nothing.
pub fn report(ui: &opentui::App, source: &Source) {
    // The name it was started by survives an update better than the file it led to, but a relative path cannot be used.
    let started = std::env::args().next().filter(|p| !p.contains(['/', '\\']) || std::path::Path::new(p).is_absolute());
    let file = || std::env::current_exe().ok()?.into_os_string().into_string().ok();
    let folder = std::env::current_dir().ok().and_then(|f| f.into_os_string().into_string().ok());
    let Some(program) = started.or_else(file) else { return };
    let command: Vec<&str> = std::iter::once(program.as_str()).chain(words(source)).collect();
    // A command the protocol cannot carry clears the older one, which is all there is to do about it.
    ui.set_program_resume(&command, folder.as_deref()).ok();
}
