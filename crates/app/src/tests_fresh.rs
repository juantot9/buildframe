//! What is new since the person last looked (`fresh.rs`).

use crate::app::App;
use crate::run::on_key;
use crate::samples;
use crate::shot::{press_with, sample};
use crate::tests::text;
use crate::tests_typing::git;
use buildframe_core::{Ended, Place, Project, Recorder};
use std::path::Path;

fn keys(app: &mut App, keys: &str) {
    press_with(app, keys, on_key);
}

fn fresh(app: &App) -> Vec<Place> {
    app.fresh().collect()
}

#[test]
fn a_change_is_new_until_it_was_on_screen_and_left_behind() {
    let mut app = sample((100, 30));
    app.open(samples::working(0));
    assert_eq!(fresh(&app), [], "nothing is new the first time");
    app.refresh(samples::working(1));
    let new = fresh(&app);
    assert_eq!(new.len(), 2);
    let screen = text(&app);
    assert!(screen.contains("2 new changes") && screen.contains("w what is new"), "{screen}");
    // Keys elsewhere do not count as looking at it.
    keys(&mut app, "<down><down>");
    assert_eq!(fresh(&app), new);
    // Nor does the page moving by itself.
    keys(&mut app, "f");
    app.refresh(samples::working(2));
    assert!(fresh(&app).len() > new.len());

    keys(&mut app, "w");
    assert_eq!(app.cursor, fresh(&app)[0], "the oldest first");
    let mut visited = vec![];
    while let Some(place) = fresh(&app).first().copied() {
        assert_eq!(app.cursor, place);
        assert!(!visited.contains(&place));
        visited.push(place);
        keys(&mut app, "w");
    }
    assert_eq!(app.notice.as_deref(), Some("Nothing else is new since you last looked."));
}

#[test]
fn scrolling_past_is_looking_and_reviewing_too() {
    let mut app = sample((100, 14));
    app.open(samples::working(0));
    app.refresh(samples::working(2));
    let all = fresh(&app).len();
    keys(&mut app, "w");
    keys(&mut app, "      ");
    let left = fresh(&app).len();
    assert!(left < all, "{left} of {all}");
    let place = *fresh(&app).last().unwrap();
    app.go(place);
    keys(&mut app, "m");
    assert!(fresh(&app).iter().all(|p| p.file != place.file));
    keys(&mut app, "u");
    assert!(fresh(&app).iter().all(|p| p.file != place.file), "it was looked at, whatever the mark says now");
}

fn turn(recorder: &mut Recorder, repo: &Path, file: &str, text: &str) {
    recorder.turn_started(&format!("Write {file}"), false).unwrap();
    std::fs::write(repo.join(file), text).unwrap();
    recorder.edited(&repo.join(file).to_string_lossy()).unwrap();
    recorder.turn_ended(Ended::Answered, None).unwrap();
}

#[test]
fn uncommitted_changes_are_new_only_in_the_window_that_saw_them_come() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    let read = || {
        let mut project = Project::open(&repo, &home).unwrap();
        let session = project.uncommitted().unwrap();
        (project, session)
    };
    let window = || {
        let (project, session) = read();
        let mut app = App::new((100, 30));
        app.project = Some(project);
        app.open(session);
        app
    };
    let mut app = window();
    assert!(app.is_loose());
    std::fs::write(repo.join("b.txt"), "two\n").unwrap();
    app.refresh(read().1);
    assert_eq!(fresh(&app).len(), 1);
    assert_eq!(fresh(&window()), []);
}

#[test]
fn what_changed_while_the_window_was_closed_is_new() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    let lines = |changed: &[usize]| {
        (1..60).map(|n| format!("{n}{}\n", if changed.contains(&n) { " changed" } else { "" })).collect::<String>()
    };
    std::fs::write(repo.join("a.txt"), lines(&[])).unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "base"]);
    let mut recorder = Recorder::open(&home, "s", "claude", &repo).unwrap().0;
    turn(&mut recorder, &repo, "a.txt", &lines(&[5]));

    let window = || {
        let mut project = Project::open(&repo, &home).unwrap();
        let session = project.session("s").unwrap();
        let mut app = App::new((100, 30));
        app.project = Some(project);
        app.open(session);
        app
    };
    assert_eq!(fresh(&window()), [], "the first time");
    turn(&mut recorder, &repo, "b.txt", "new\n");
    turn(&mut recorder, &repo, "a.txt", &lines(&[5, 50]));

    let new = [Place::start(1, 0), Place::start(2, 0)];
    assert_eq!(fresh(&window()), new);
    // Looked at by nobody, so new in the next window as well. There, one is read and the window closed on the other.
    let mut app = window();
    assert_eq!((app.cursor, fresh(&app)), (new[1], new.to_vec()));
    keys(&mut app, "w");
    assert_eq!(app.cursor, new[0]);
    keys(&mut app, "w");
    assert_eq!(fresh(&app), [new[1]]);
    assert_eq!(fresh(&window()), [new[1]]);
    keys(&mut app, "q");
    assert_eq!(fresh(&window()), []);
}
