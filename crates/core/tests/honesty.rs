//! What BuildFrame may claim when it did not see everything: whose a change is, and what became of a message.

use buildframe_core::*;
use std::path::PathBuf;
use std::process::Command;

fn desk() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
    std::fs::create_dir(&repo).unwrap();
    assert!(Command::new("git").arg("-C").arg(&repo).args(["init", "-q"]).status().unwrap().success());
    std::fs::write(repo.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    (dir, repo, home)
}

#[test]
fn a_file_two_sessions_edited_at_once_is_credited_to_neither() {
    let (_dir, repo, home) = desk();
    let open = |id: &str| Recorder::open(&home, id, "claude", &repo).unwrap().0;
    let (mut one, mut two) = (open("one"), open("two"));
    let file = repo.join("a.txt");
    one.turn_started("One", false).unwrap();
    two.turn_started("Two", false).unwrap();
    std::fs::write(&file, "ONE\ntwo\nthree\n").unwrap();
    one.edited(&file.to_string_lossy()).unwrap();
    std::fs::write(&file, "ONE\ntwo\nTHREE\n").unwrap();
    two.edited(&file.to_string_lossy()).unwrap();
    one.turn_ended(Ended::Answered, None).unwrap();
    two.turn_ended(Ended::Answered, None).unwrap();
    let mut project = Project::open(&repo, &home).unwrap();
    for id in ["one", "two"] {
        assert_eq!(project.session(id).unwrap().steps[0].files[0].author, Author::Shared, "in {id}");
    }
}

#[test]
fn a_message_whose_session_was_killed_is_unknown_at_once() {
    let (_dir, repo, home) = desk();
    let mut recorder = Recorder::open(&home, "s", "claude", &repo).unwrap().0;
    recorder.turn_started("Go", false).unwrap();
    std::fs::write(repo.join("a.txt"), "ONE\ntwo\nthree\n").unwrap();
    recorder.edited(&repo.join("a.txt").to_string_lossy()).unwrap();
    recorder.turn_ended(Ended::Answered, None).unwrap();
    let mut project = Project::open(&repo, &home).unwrap();
    let session = project.session("s").unwrap();
    let place = Place::default();
    let (anchor, quote) = (session.anchor(place).unwrap(), session.line(place).unwrap().text.clone());
    project.write_comment("s", &anchor, &quote, "Why?").unwrap();
    project.send(&session, "s").unwrap();
    recorder.next_message().unwrap().unwrap();
    let mut state = || project.session("s").unwrap().comments.values().next().unwrap().state;
    assert_eq!(state(), CommentState::Working);
    // It stops beating and writes nothing more, as when the process is killed.
    let found = std::fs::read_dir(&home).unwrap().flatten().map(|f| f.path());
    let file = found.into_iter().find(|f| f.extension().is_some_and(|e| e == "db" || e == "sqlite")).unwrap();
    rusqlite::Connection::open(file).unwrap().execute("update sessions set seen = 0", []).unwrap();
    assert_eq!(state(), CommentState::Unknown);
}
