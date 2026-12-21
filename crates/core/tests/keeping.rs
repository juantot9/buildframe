//! Deleting, pinning and cleaning up sessions, and the pictures they no longer need.

use buildframe_core::*;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(repo: &Path, args: &[&str]) -> String {
    let settings = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let out = Command::new("git").arg("-C").arg(repo).args(settings).args(args).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().into()
}

struct Desk {
    _dir: tempfile::TempDir,
    repo: PathBuf,
    home: PathBuf,
}

impl Desk {
    fn new() -> Desk {
        let dir = tempfile::tempdir().unwrap();
        let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
        std::fs::create_dir(&repo).unwrap();
        git(&repo, &["init", "-q"]);
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-qm", "base"]);
        Desk { _dir: dir, repo, home }
    }
    /// A finished session with one Step that wrote this text.
    fn session(&self, id: &str, text: &str) {
        let mut recorder = Recorder::open(&self.home, id, "claude", &self.repo).unwrap().0;
        recorder.turn_started(&format!("Write {text}"), false).unwrap();
        std::fs::write(self.repo.join("a.txt"), text).unwrap();
        recorder.edited(&self.repo.join("a.txt").to_string_lossy()).unwrap();
        recorder.turn_ended(Ended::Answered, None).unwrap();
    }
    fn project(&self) -> Project {
        Project::open(&self.repo, &self.home).unwrap()
    }
    fn ids(&self) -> Vec<String> {
        self.project().sessions().unwrap().into_iter().map(|s| s.id).collect()
    }
    /// How many objects BuildFrame keeps for this repository.
    fn kept(&self) -> usize {
        let trees = std::fs::read_dir(self.home.join("trees")).unwrap().next().unwrap().unwrap().path();
        let objects = trees.join("objects");
        let loose = std::fs::read_dir(&objects).unwrap().flatten().filter(|e| e.file_name().len() == 2);
        let loose: usize = loose.map(|d| std::fs::read_dir(d.path()).unwrap().count()).sum();
        let packs = std::fs::read_dir(objects.join("pack"))
            .map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "idx")).count())
            .unwrap_or(0);
        let packed: usize = std::fs::read_dir(objects.join("pack"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "pack"))
            .map(|e| {
                git(&self.repo, &["verify-pack", "-v", &e.path().to_string_lossy()])
                    .lines()
                    .filter(|l| l.contains(" blob ") || l.contains(" tree "))
                    .count()
            })
            .sum();
        assert!(packs <= 1);
        loose + packed
    }
}

#[test]
fn deleting_a_session_removes_it_and_what_only_it_needed() {
    let desk = Desk::new();
    desk.session("old", "old words\n");
    // Put back as it was, so only the old session needs those words.
    std::fs::write(desk.repo.join("a.txt"), "one\n").unwrap();
    desk.session("new", "new words\n");
    let before = desk.kept();
    let mut project = desk.project();
    project.delete("old").unwrap();
    assert_eq!(desk.ids(), ["new"]);
    assert!(desk.kept() < before, "{} then {}", before, desk.kept());
    // What is left still reads, and recording goes on from the same pictures.
    assert_eq!(project.session("new").unwrap().steps.len(), 1);
    desk.session("new", "more words\n");
    assert_eq!(project.session("new").unwrap().steps.len(), 2);
    // The repository's own objects were never ours to drop.
    git(&desk.repo, &["fsck", "--no-progress"]);
}

#[test]
fn a_session_being_recorded_is_never_deleted() {
    let desk = Desk::new();
    let recorder = Recorder::open(&desk.home, "live", "claude", &desk.repo).unwrap().0;
    assert!(matches!(desk.project().delete("live"), Err(Error::StillRecording)));
    assert_eq!(desk.project().clean(Some(0)).unwrap(), 0);
    drop(recorder);
    assert_eq!(desk.project().clean(Some(0)).unwrap(), 1);
}

#[test]
fn the_clean_up_keeps_pinned_and_recent_sessions() {
    let desk = Desk::new();
    desk.session("one", "1\n");
    desk.session("two", "2\n");
    desk.session("three", "3\n");
    let mut project = desk.project();
    project.pin("two", true).unwrap();
    assert_eq!(project.clean(None).unwrap(), 0);
    assert_eq!(project.clean(Some(30)).unwrap(), 0);
    assert_eq!(project.clean(Some(0)).unwrap(), 2);
    assert_eq!(desk.ids(), ["two"]);
    let info = &project.sessions().unwrap()[0];
    assert!(info.pinned && info.steps == 1);
}

#[test]
fn a_comment_sent_from_a_commit_to_a_deleted_session_is_not_lost() {
    let desk = Desk::new();
    desk.session("s", "x\n");
    let mut project = desk.project();
    let commit = project.commit_steps("HEAD").unwrap();
    let place = Place::default();
    let quote = commit.line(place).unwrap().text.clone();
    project.write_comment(&commit.id, &commit.anchor(place).unwrap(), &quote, "Why?").unwrap();
    let recorder = Recorder::open(&desk.home, "s", "claude", &desk.repo).unwrap().0;
    project.send(&commit, "s").unwrap();
    drop(recorder);
    project.delete("s").unwrap();
    let comment = &project.commit_steps("HEAD").unwrap().comments[&place];
    assert_eq!((comment.text.as_str(), comment.state), ("Why?", CommentState::NotSent));
}
