//! Commits read as Steps.

use buildframe_core::*;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Desk {
    _dir: tempfile::TempDir,
    repo: PathBuf,
    home: PathBuf,
}

fn git(repo: &Path, args: &[&str]) -> String {
    let settings = ["-c", "user.name=Ana", "-c", "user.email=a@example.com", "-c", "core.autocrlf=false"];
    let out = Command::new("git").arg("-C").arg(repo).args(settings).args(args).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().into()
}

impl Desk {
    /// Three commits on main: "First", "Second" and "Third".
    fn new() -> Desk {
        let dir = tempfile::tempdir().unwrap();
        let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
        std::fs::create_dir(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        let desk = Desk { _dir: dir, repo, home };
        desk.commit("First", "one\n");
        desk.commit("Second", "one\ntwo\n");
        desk.commit("Third", "one\nTWO\n");
        desk
    }
    fn commit(&self, title: &str, text: &str) {
        std::fs::write(self.repo.join("a.txt"), text).unwrap();
        git(&self.repo, &["add", "-A"]);
        git(&self.repo, &["commit", "-qm", title]);
    }
    fn project(&self) -> Project {
        Project::open(&self.repo, &self.home).unwrap()
    }
    fn titles(&self, name: &str) -> Vec<String> {
        self.project().commit_steps(name).unwrap().steps.into_iter().map(|s| s.title).collect()
    }
}

#[test]
fn one_commit_or_a_range_in_the_order_they_were_made() {
    let desk = Desk::new();
    assert_eq!(desk.titles("HEAD"), ["Third"]);
    assert_eq!(desk.titles("HEAD~2..HEAD"), ["Second", "Third"]);
    assert_eq!(desk.titles("HEAD~1.."), ["Third"]);
    // The very first commit has nothing before it.
    let first = desk.project().commit_steps("HEAD~2").unwrap();
    assert_eq!((first.steps[0].files[0].status, first.steps[0].files[0].size()), ("added", (1, 0)));
    assert_eq!(first.steps[0].commit.as_ref().unwrap().author, "Ana");
    let listed: Vec<_> = desk.project().commits().into_iter().map(|c| c.title).collect();
    let all = desk.project().commits();
    // What the picker asks for, whichever end was chosen first.
    for (a, b, titles) in
        [(2, 0, vec!["First", "Second", "Third"]), (0, 1, vec!["Second", "Third"]), (1, 1, vec!["Second"])]
    {
        let (newest, oldest) = (&all[a.min(b)], &all[a.max(b)]);
        let name = if a == b { newest.id.clone() } else { format!("{}^..{}", oldest.id, newest.id) };
        assert_eq!(desk.titles(&name), titles, "{name}");
    }
    assert_eq!(listed, ["Third", "Second", "First"]);
}

#[test]
fn a_merge_shows_what_it_brought_and_three_dots_start_at_the_fork() {
    let desk = Desk::new();
    git(&desk.repo, &["checkout", "-qb", "side", "HEAD~1"]);
    std::fs::write(desk.repo.join("b.txt"), "side\n").unwrap();
    git(&desk.repo, &["add", "-A"]);
    git(&desk.repo, &["commit", "-qm", "On the side"]);
    assert_eq!(desk.titles("main...side"), ["On the side"]);
    git(&desk.repo, &["checkout", "-q", "main"]);
    git(&desk.repo, &["merge", "-q", "--no-ff", "-m", "Merge", "side"]);
    let merge = desk.project().commit_steps("HEAD").unwrap();
    let paths: Vec<_> = merge.steps[0].files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["b.txt"]);
}

#[test]
fn a_name_git_does_not_know_is_refused_plainly() {
    let desk = Desk::new();
    for name in ["nothing", "HEAD..HEAD", "--all", "a..b", ""] {
        let said = desk.project().commit_steps(name).map(|s| s.steps.len());
        // An empty name is not a commit either.
        assert!(matches!(said, Err(Error::NoCommit(_))), "{name}: {said:?}");
    }
    let empty = desk.home.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    git(&empty, &["init", "-q"]);
    assert!(Project::open(&empty, &desk.home).unwrap().commits().is_empty());
}

#[test]
fn comments_and_marks_stay_with_the_commit() {
    let desk = Desk::new();
    let mut project = desk.project();
    let range = project.commit_steps("HEAD~2..").unwrap();
    let place = Place { step: 1, line: 2, ..Place::default() };
    let write = |session: &Session, place: Place, text: &str| {
        let quote = session.line(place).unwrap().text.clone();
        desk.project().write_comment(&session.id, &session.anchor(place).unwrap(), &quote, text).unwrap();
    };
    write(&range, place, "Why capitals?");
    write(&range, Place::default(), "On the second");
    project.set_reviewed(&range.id, range.steps[1].id, &range.steps[1].files[0], true).unwrap();
    // The code moved on, but the commit did not.
    desk.commit("Fourth", "gone\n");
    let alone = project.commit_steps("HEAD~1").unwrap();
    assert!(alone.is_reviewed(0, 0));
    let comment = &alone.comments[&Place { step: 0, ..place }];
    assert_eq!((comment.text.as_str(), comment.original.as_deref()), ("Why capitals?", None));

    // It goes to an open session, says which commit it is about, and leaves the unseen comment alone.
    let mut recorder = Recorder::open(&desk.home, "s", "claude", &desk.repo).unwrap().0;
    assert_eq!(project.send(&alone, "s").unwrap(), Some(1));
    let short = git(&desk.repo, &["rev-parse", "HEAD~1"])[..8].to_string();
    let message = recorder.next_message().unwrap().unwrap();
    assert_eq!(message.text, format!("Why capitals?\n\na.txt:2 in commit {short}\n> TWO"));
    recorder.turn_started(&message.text, true).unwrap();
    recorder.turn_ended(Ended::Answered, Some("For emphasis.")).unwrap();
    let range = project.commit_steps("HEAD~3..HEAD~1").unwrap();
    assert_eq!(range.comments[&place].answer.as_deref(), Some("For emphasis."));
    assert_eq!(range.unsent(), 1);
    // The question is a Step of the session that answered.
    assert_eq!(project.session("s").unwrap().steps[0].title, "Why capitals?");
}
