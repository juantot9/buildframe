//! Clearing Steps hides them and loses nothing.

use buildframe_core::*;
use std::path::{Path, PathBuf};

struct Desk {
    _dir: tempfile::TempDir,
    repo: PathBuf,
    home: PathBuf,
}

fn desk() -> Desk {
    let dir = tempfile::tempdir().unwrap();
    let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
    std::fs::create_dir(&repo).unwrap();
    assert!(std::process::Command::new("git").arg("-C").arg(&repo).args(["init", "-q"]).status().unwrap().success());
    Desk { _dir: dir, repo, home }
}

fn turn(recorder: &mut Recorder, repo: &Path, text: &str) {
    recorder.turn_started(text, false).unwrap();
    std::fs::write(repo.join("a.txt"), text).unwrap();
    recorder.edited(&repo.join("a.txt").to_string_lossy()).unwrap();
}

fn titles(session: &Session) -> Vec<&str> {
    session.steps.iter().map(|s| s.title.as_str()).collect()
}

#[test]
fn a_cleared_step_leaves_the_list_and_comes_back_whole() {
    let desk = desk();
    let mut recorder = Recorder::open(&desk.home, "s", "claude", &desk.repo).unwrap().0;
    for text in ["one", "two", "three"] {
        turn(&mut recorder, &desk.repo, text);
        recorder.turn_ended(Ended::Answered, None).unwrap();
    }
    let mut project = Project::open(&desk.repo, &desk.home).unwrap();
    let whole = project.session("s").unwrap();
    project.set_reviewed("s", whole.steps[0].id, &whole.steps[0].files[0], true).unwrap();
    let whole = project.session("s").unwrap();
    let ids: Vec<i64> = whole.steps.iter().map(|s| s.id).collect();
    assert!(project.changed() && !project.changed());

    let mut other = Project::open(&desk.repo, &desk.home).unwrap();
    assert_eq!(other.clear_steps("s", &ids[..2]).unwrap(), ids[..2]);
    assert!(project.changed(), "other windows read again");
    let after = project.session("s").unwrap();
    assert_eq!((titles(&after), after.cleared), (vec!["three"], 2));

    // Recording goes on, and only the Steps asked for come back.
    turn(&mut recorder, &desk.repo, "four");
    recorder.turn_ended(Ended::Answered, None).unwrap();
    project.bring_back("s", Some(&ids[1..2])).unwrap();
    assert_eq!(titles(&project.session("s").unwrap()), ["two", "three", "four"]);
    project.bring_back("s", None).unwrap();
    let back = project.session("s").unwrap();
    assert_eq!((back.cleared, back.steps.len()), (0, 4));
    assert_eq!((&back.steps[..3], back.is_reviewed(0, 0)), (&whole.steps[..], true));
}

#[test]
fn what_still_waits_for_someone_is_never_cleared() {
    let desk = desk();
    let mut recorder = Recorder::open(&desk.home, "s", "claude", &desk.repo).unwrap().0;
    turn(&mut recorder, &desk.repo, "one");
    let mut project = Project::open(&desk.repo, &desk.home).unwrap();
    let running = project.session("s").unwrap().steps[0].id;
    assert!(project.clear_steps("s", &[running]).unwrap().is_empty(), "the agent is working on it");
    recorder.turn_ended(Ended::Answered, None).unwrap();

    let session = project.session("s").unwrap();
    let place = Place::default();
    let quote = &session.line(place).unwrap().text;
    project.write_comment("s", &session.anchor(place).unwrap(), quote, "Why?").unwrap();
    assert!(project.clear_steps("s", &[running]).unwrap().is_empty(), "a comment is not sent");
    let session = project.session("s").unwrap();
    project.send(&session, "s").unwrap();
    assert!(project.clear_steps("s", &[running]).unwrap().is_empty(), "it is waiting for the agent");

    let message = recorder.next_message().unwrap().unwrap();
    recorder.turn_started(&message.text, true).unwrap();
    recorder.turn_ended(Ended::Answered, Some("Because.")).unwrap();
    assert_eq!(project.clear_steps("s", &[running]).unwrap(), [running]);
    project.bring_back("s", None).unwrap();
    let comment = &project.session("s").unwrap().comments[&place];
    assert_eq!((comment.text.as_str(), comment.answer.as_deref()), ("Why?", Some("Because.")));
}
