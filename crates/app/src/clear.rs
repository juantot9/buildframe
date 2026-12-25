//! Clearing Steps: off the list, not deleted. `u` or the list's first row brings them back.

use crate::app::{App, Focus};
use crate::panel::{self, Item};
use buildframe_core::{CommentState, Place, Session};

fn steps(count: usize) -> String {
    if count == 1 { "1 Step".into() } else { format!("{count} Steps") }
}

/// Why this Step cannot be cleared now. The core holds the same rule for what this window has not read.
fn stays(app: &App, step: usize) -> Option<&'static str> {
    let waits = |s| matches!(s, CommentState::NotSent | CommentState::Waiting | CommentState::Working);
    if app.session.steps[step].working {
        Some("the agent is still working on it")
    } else if app.session.comments.iter().any(|(p, c)| p.step == step && waits(c.state)) {
        Some("it has a comment not sent or not finished")
    } else {
        None
    }
}

pub fn this(app: &mut App, step: usize) {
    clear(app, step..step + 1, step);
}

pub fn earlier(app: &mut App, step: usize) {
    if step == 0 {
        app.notice = Some("There is no Step before this one.".into());
        return;
    }
    clear(app, 0..step, step);
}

/// Clears the ones that can be, and says how many stay. The list goes on at `at`, or at the next Step left.
fn clear(app: &mut App, range: std::ops::Range<usize>, at: usize) {
    if app.is_loose() {
        app.notice = Some("Only the Steps of a recorded session can be cleared.".into());
        return;
    }
    let range = range.start..range.end.min(app.session.steps.len());
    let asked = range.len();
    let why = range.clone().find_map(|s| stays(app, s));
    let ids: Vec<i64> = range.filter(|s| stays(app, *s).is_none()).map(|s| app.session.steps[s].id).collect();
    let mut done = ids.clone();
    app.notice = None;
    if !ids.is_empty() {
        app.save(|project, session| {
            done.clear();
            done = project.clear_steps(session, &ids)?;
            Ok(())
        });
    }
    if done.is_empty() {
        let why = why.unwrap_or("it has a comment not sent or not finished");
        app.notice.get_or_insert(if asked == 1 {
            format!("This Step stays: {why}.")
        } else {
            "Those Steps stay: they have comments not sent or not finished.".into()
        });
        return;
    }
    take_out(app, &done, at);
    let kept = match asked - done.len() {
        0 => String::new(),
        n => format!(" {} with unfinished comments stayed.", steps(n)),
    };
    app.notice = Some(format!("{} cleared.{kept} u undoes it", steps(done.len())));
    app.last_mark.clear();
    app.last_clear = done;
}

fn take_out(app: &mut App, gone: &[i64], at: usize) {
    let old = &app.session;
    let left: Vec<usize> = (0..old.steps.len()).filter(|s| !gone.contains(&old.steps[*s].id)).collect();
    let new = |step: usize| left.iter().position(|s| *s == step);
    // The next Step left, or the last one when there is none after it.
    let near = |step: usize| left.iter().copied().find(|s| *s >= step).or(left.last().copied());
    let session = Session {
        steps: left.iter().map(|s| old.steps[*s].clone()).collect(),
        comments: (old.comments.iter())
            .filter_map(|(p, c)| Some((Place { step: new(p.step)?, ..*p }, c.clone())))
            .collect(),
        marks: old.marks.iter().filter_map(|((s, f), m)| Some(((new(*s)?, *f), *m))).collect(),
        cleared: old.cleared + gone.len(),
        id: old.id.clone(),
        harness: old.harness.clone(),
        open: old.open,
    };
    let chosen = near(at).and_then(new);
    let moved = new(app.cursor.step).is_none();
    if let Some(next) = near(app.cursor.step).filter(|_| moved) {
        app.cursor = app.first_left(next);
    }
    app.refresh(session);
    if moved {
        app.show_start();
    }
    if let Some(step) = chosen {
        let items = panel::items(app);
        app.panel_at = items.iter().position(|i| *i == Item::Step(step)).unwrap_or(0);
    }
}

/// Brings back what the last clearing took. False when there is none to undo.
pub fn undo(app: &mut App) -> bool {
    let last = std::mem::take(&mut app.last_clear);
    if last.is_empty() {
        // With nothing else on screen, u is the way back.
        let all = app.session.steps.is_empty() && app.session.cleared > 0;
        if all {
            bring_back(app);
        }
        return all;
    }
    // The next reading of the session shows them.
    app.notice = Some(format!("{} back on the list.", steps(last.len())));
    app.save(|project, session| project.bring_back(session, Some(&last)));
    true
}

pub fn bring_back(app: &mut App) {
    if app.session.cleared == 0 {
        app.notice = Some("No Step of this session is cleared.".into());
        return;
    }
    app.last_clear.clear();
    app.notice = Some(format!("{} back on the list.", steps(app.session.cleared)));
    app.save(|project, session| project.bring_back(session, None));
}

/// After a reading in which Steps came or went before others: what is kept by number starts over.
pub fn renumbered(app: &mut App) {
    app.opened.clear();
    let count = app.session.steps.len();
    app.over_step = app.over_step.min(count.saturating_sub(1));
    if count == 0 && matches!(app.focus, Focus::Panel | Focus::Overview | Focus::Writing) {
        app.leave_panel();
    }
    let items = panel::items(app);
    app.panel_at = panel::current(app, &items);
}
