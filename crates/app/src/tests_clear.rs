//! Clearing Steps from the list, and the colours of sizes.

use crate::app::{App, Focus};
use crate::panel::{Item, items};
use crate::shot::{press, sample};
use crate::tests::text;
use buildframe_core::{Ended, Project, Recorder};

fn titles(app: &App) -> Vec<&str> {
    app.session.steps.iter().map(|s| s.title.as_str()).collect()
}

fn on_step(app: &mut App, step: usize) {
    press(app, "<tab>");
    app.panel_at = items(app).iter().position(|i| *i == Item::Step(step)).unwrap();
}

#[test]
fn clearing_a_step_keeps_the_place_the_comments_and_the_marks() {
    for size in [(60, 30), (130, 40)] {
        let mut app = sample(size);
        press(&mut app, "]<down><down>");
        let (line, comments) = (app.session.line(app.cursor).cloned(), app.session.comments.len());
        on_step(&mut app, 1);
        press(&mut app, "x");
        assert_eq!((app.session.steps.len(), app.session.cleared), (5, 1));
        assert!(!titles(&app).contains(&"Your edits"));
        assert_eq!(app.session.line(app.cursor).cloned(), line);
        assert_eq!(app.session.comments.len(), comments);
        assert!(app.session.is_reviewed(0, 0) && app.session.is_reviewed(4, 2));
        // The list goes on at the Step after it, so the same key clears the next one.
        assert_eq!(items(&app)[app.panel_at], Item::Step(1));
        assert_eq!(app.focus, Focus::Panel);
        press(&mut app, "x");
        assert_eq!(app.session.cleared, 2);
        app.panel_at = 0;
        assert!(text(&app).contains("2 cleared"), "{}", text(&app));
    }
}

#[test]
fn everything_before_a_step_is_cleared_at_once() {
    let mut app = sample((130, 40));
    on_step(&mut app, 5);
    press(&mut app, "X");
    assert_eq!((app.session.steps.len(), app.session.cleared, app.cursor.step), (1, 5, 0));
    assert_eq!(items(&app)[app.panel_at], Item::Step(0));
    press(&mut app, "o");
    assert!(text(&app).contains("1 Steps · 5 cleared · 9 files"));
}

#[test]
fn a_step_with_unfinished_comments_or_an_agent_at_work_stays() {
    let mut app = sample((130, 40));
    on_step(&mut app, 5);
    press(&mut app, "x");
    assert_eq!(app.session.steps.len(), 6);
    assert!(app.notice.as_deref().unwrap().contains("comment not sent"));
    app.open(crate::samples::working(1));
    on_step(&mut app, 6);
    press(&mut app, "x");
    assert_eq!(app.session.steps.len(), 7);
    assert!(app.notice.as_deref().unwrap().contains("still working"));
}

#[test]
fn commits_are_not_cleared() {
    let mut app = sample((130, 40));
    app.session.harness.clear();
    on_step(&mut app, 0);
    press(&mut app, "x");
    assert_eq!(app.session.steps.len(), 6);
}

#[test]
fn clearing_the_last_step_says_so_and_u_brings_steps_back() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
    std::fs::create_dir_all(&repo).unwrap();
    let made = std::process::Command::new("git").arg("-C").arg(&repo).args(["init", "-q"]).status().unwrap();
    assert!(made.success());
    let mut recorder = Recorder::open(&home, "s", "claude", &repo).unwrap().0;
    for name in ["one.txt", "two.txt"] {
        recorder.turn_started(&format!("Write {name}"), false).unwrap();
        std::fs::write(repo.join(name), "x\n").unwrap();
        recorder.edited(&repo.join(name).to_string_lossy()).unwrap();
        recorder.turn_ended(Ended::Answered, None).unwrap();
    }
    let mut project = Project::open(&repo, &home).unwrap();
    let mut app = App::new((130, 40));
    app.open(project.session("s").unwrap());
    app.project = Some(Project::open(&repo, &home).unwrap());
    // What the worker does when the database changed.
    let mut read = |app: &mut App| app.refresh(project.session("s").unwrap());
    press(&mut app, "<tab>g");
    press(&mut app, "x");
    read(&mut app);
    assert_eq!(titles(&app), ["Write two.txt"]);
    press(&mut app, "u");
    read(&mut app);
    assert_eq!(titles(&app), ["Write one.txt", "Write two.txt"]);
    press(&mut app, "<esc>");
    on_step(&mut app, 0);
    press(&mut app, "xx");
    assert!(text(&app).contains("Every Step is cleared"), "{}", text(&app));
    assert_eq!(app.focus, Focus::Reader);
    for keys in ["<tab><down><enter>", "<esc>", "o", "v", "<esc>", " ", "?<esc>"] {
        press(&mut app, keys);
        text(&app);
    }
    read(&mut app);
    // The first row of the list brings back whatever is left.
    press(&mut app, "u");
    read(&mut app);
    assert_eq!((app.session.steps.len(), app.session.cleared), (2, 0));
}

#[test]
fn sizes_wear_the_colours_of_their_lines() {
    let app = sample((130, 40));
    let t = app.theme();
    let spans = crate::tint::sizes(&t, t.quiet(), "9 files  +79 −14 · +0 −x");
    let seen: Vec<_> = spans.iter().map(|(text, style)| (text.as_str(), style.fg)).collect();
    let quiet = t.quiet().fg;
    assert_eq!(seen, [("9 files  ", quiet), ("+79 ", Some(t.p.plus)), ("−14 ", Some(t.p.minus)), ("· +0 −x", quiet)]);
}
