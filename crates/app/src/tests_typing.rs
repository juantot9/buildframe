//! A comment is saved after a pause in typing and when it is left, not on every key (`typing.rs`).

use crate::app::{App, Focus};
use crate::shot::press;
use buildframe_core::{Project, Session};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

pub fn git(repo: &Path, args: &[&str]) {
    let settings = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "core.autocrlf=false"];
    let out = Command::new("git").arg("-C").arg(repo).args(settings).args(args).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

/// What a second window would read now.
fn saved(repo: &Path, home: &Path) -> Option<String> {
    let session: Session = Project::open(repo, home).unwrap().uncommitted().unwrap();
    session.comments.values().next().map(|c| c.text.clone())
}

#[test]
fn a_comment_is_saved_after_a_pause_and_when_it_is_left() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    std::fs::write(repo.join("a.txt"), "one\ntwo\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "base"]);
    std::fs::write(repo.join("a.txt"), "one\nthree\n").unwrap();

    let mut project = Project::open(&repo, &home).unwrap();
    let mut app = App::new((100, 30));
    app.open(project.uncommitted().unwrap());
    app.project = Some(project);
    press(&mut app, "chi");
    assert_eq!(app.focus, Focus::Writing);
    assert_eq!(saved(&repo, &home), None, "not on every key");

    // News read while typing keeps what is on screen.
    project = Project::open(&repo, &home).unwrap();
    app.refresh(project.uncommitted().unwrap());
    assert_eq!(app.session.comments.values().next().unwrap().text, "hi");

    app.typing = Some(Instant::now() - Duration::from_secs(1));
    app.tick();
    assert_eq!(saved(&repo, &home).as_deref(), Some("hi"), "after a pause");

    press(&mut app, "!<enter>");
    assert_eq!(saved(&repo, &home).as_deref(), Some("hi!"), "at once when left");
    assert!(app.typing.is_none());
}
