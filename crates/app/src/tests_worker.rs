//! What reaches the screen from the thread that reads.

use crate::app::Focus;
use crate::shot::{press, sample};
use crate::worker::{Source, Worker};
use buildframe_core::{Recorder, Session};
use std::process::Command;
use std::sync::mpsc::channel;
use std::time::Duration;

#[test]
fn a_session_that_opens_is_heard_of_while_git_changes_are_read() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
    std::fs::create_dir(&repo).unwrap();
    assert!(Command::new("git").arg("-C").arg(&repo).args(["init", "-q"]).status().unwrap().success());
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    let (tell, told) = channel();
    let tell = move |news: Result<crate::worker::News, String>| tell.send(news.map(|n| n.sessions)).is_ok();
    let _worker = Worker::start(repo.clone(), home.clone(), Source::Git, None, tell);
    let next = || told.recv_timeout(Duration::from_secs(20)).expect("nothing was told").unwrap();
    assert!(next().is_empty());
    // The changes stay the same: only who can take a message is new.
    let _recorder = Recorder::open(&home, "s1", "claude", &repo).unwrap();
    assert!(next().iter().any(|s| s.id == "s1" && s.open));
}

#[test]
fn the_overview_closes_when_nothing_is_left_in_it() {
    let mut app = sample((130, 40));
    press(&mut app, "o");
    assert_eq!(app.focus, Focus::Overview);
    let id = app.session.id.clone();
    app.refresh(Session { id, ..Default::default() });
    assert_eq!(app.focus, Focus::Reader);
    press(&mut app, "<right><down><enter>");
}

#[test]
fn the_overview_stays_on_its_step_when_an_empty_one_leaves() {
    let mut app = sample((130, 40));
    let before = app.session.clone();
    let mut talking = before.clone();
    let last = talking.steps.last().unwrap().clone();
    // The agent answers without changing code: its Step is there only while it works.
    talking.steps.push(buildframe_core::Step { id: last.id + 100, files: vec![], working: true, ..last });
    app.refresh(talking.clone());
    press(&mut app, "o<right><right><right><right><right><right>");
    assert_eq!(app.over_step, talking.steps.len() - 1);
    app.refresh(before.clone());
    assert!(crate::tests::text(&app).contains("Everything this session changed"));
    press(&mut app, "<left>");
    let id = app.session.steps[app.over_step].id;
    app.refresh(talking);
    assert_eq!(app.session.steps[app.over_step].id, id);
}
