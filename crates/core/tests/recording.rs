//! What a real session does, told to the recorder, and what the app then reads.

use buildframe_core::*;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Desk {
    _dir: tempfile::TempDir,
    repo: PathBuf,
    home: PathBuf,
}

fn git(repo: &Path, args: &[&str]) -> String {
    let settings = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "core.autocrlf=false"];
    let out = Command::new("git").arg("-C").arg(repo).args(settings).args(args).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().into()
}

impl Desk {
    fn new() -> Desk {
        let dir = tempfile::tempdir().unwrap();
        let (repo, home) = (dir.path().join("my repo"), dir.path().join("home"));
        std::fs::create_dir_all(repo.join("src")).unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["config", "core.autocrlf", "false"]);
        std::fs::write(repo.join("src/a.ts"), "one\ntwo\nthree\n").unwrap();
        std::fs::write(repo.join("b.txt"), "keep\n").unwrap();
        std::fs::write(repo.join(".gitignore"), ".env\n").unwrap();
        std::fs::write(repo.join(".env"), "KEY=1\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-qm", "base"]);
        Desk { _dir: dir, repo, home }
    }
    fn write(&self, path: &str, text: &str) {
        std::fs::write(self.repo.join(path), text).unwrap();
    }
    fn recorder(&self, id: &str) -> Recorder {
        Recorder::open(&self.home, id, "claude", &self.repo).unwrap().0
    }
    fn project(&self) -> Project {
        Project::open(&self.repo.join("src"), &self.home).unwrap()
    }
    fn session(&self, id: &str) -> Session {
        self.project().session(id).unwrap()
    }
    /// Writes a comment on this line of the first change and returns its anchor.
    fn comment(&self, id: &str, text: &str, line: usize) -> Anchor {
        let project = self.project();
        let session = self.session(id);
        let place = Place { line, ..Place::default() };
        let anchor = session.anchor(place).unwrap();
        project.write_comment(id, &anchor, &session.line(place).unwrap().text, text).unwrap();
        anchor
    }
    fn send(&self, id: &str) -> Option<usize> {
        self.project().send(&self.session(id), id).unwrap()
    }
    fn state(&self, id: &str) -> Vec<CommentState> {
        self.session(id).comments.values().map(|c| c.state).collect()
    }
}

fn authors(step: &Step) -> Vec<(&str, &str)> {
    step.files.iter().map(|f| (f.path.as_str(), f.author.short())).collect()
}

/// One recorded turn in which the agent edits a file.
fn edit_turn(desk: &Desk, recorder: &mut Recorder, message: &str, text: &str) {
    recorder.turn_started(message, false).unwrap();
    desk.write("src/a.ts", text);
    recorder.edited(&desk.repo.join("src/a.ts").to_string_lossy()).unwrap();
    recorder.turn_ended(Ended::Answered, None).unwrap();
}

#[test]
fn steps_say_what_changed_and_who_changed_it() {
    let desk = Desk::new();
    let mut recorder = desk.recorder("s");
    recorder.turn_started("Change two", false).unwrap();
    desk.write("src/a.ts", "one\nTWO\nthree\n");
    recorder.edited(&desk.repo.join("src/a.ts").to_string_lossy()).unwrap();
    recorder.shell_starting("printf x > made.txt\necho more").unwrap();
    desk.write("made.txt", "x");
    recorder.shell_ended().unwrap();
    desk.write("b.txt", "nobody said\n");
    recorder.turn_ended(Ended::Answered, None).unwrap();
    // Only conversation: not a Step.
    recorder.turn_started("Thanks", false).unwrap();
    recorder.turn_ended(Ended::Answered, None).unwrap();
    desk.write("src/a.ts", "one\nTWO\nthree\nmine\n");
    recorder.turn_started("Go on", false).unwrap();

    let session = desk.session("s");
    let titles: Vec<_> = session.steps.iter().map(|s| (s.title.as_str(), s.kind, s.working)).collect();
    assert_eq!(
        titles,
        [
            ("Change two", StepKind::Message, false),
            ("Your edits", StepKind::Yours, false),
            ("Go on", StepKind::Message, true)
        ]
    );
    assert_eq!(authors(&session.steps[0]), [("b.txt", "unknown"), ("made.txt", "shell"), ("src/a.ts", "agent")]);
    assert_eq!(session.steps[0].files[1].author, Author::Shell("printf x > made.txt".into()));
    assert_eq!(authors(&session.steps[1]), [("src/a.ts", "you")]);
    assert!(session.open);
}

#[test]
fn the_repository_is_only_read_and_ignored_files_stay_out() {
    let desk = Desk::new();
    let before = (git(&desk.repo, &["count-objects"]), std::fs::read(desk.repo.join(".git/index")).unwrap());
    let mut recorder = desk.recorder("s");
    desk.write(".env", "KEY=2\n");
    edit_turn(&desk, &mut recorder, "Edit", "changed\n");
    assert_eq!(desk.session("s").steps[0].files.len(), 1);
    assert_eq!(before, (git(&desk.repo, &["count-objects"]), std::fs::read(desk.repo.join(".git/index")).unwrap()));
}

#[test]
fn a_session_that_comes_back_keeps_its_steps_and_shows_what_happened_outside() {
    let desk = Desk::new();
    let mut recorder = desk.recorder("s");
    edit_turn(&desk, &mut recorder, "First", "one\n");
    drop(recorder);
    assert!(!desk.session("s").open);
    desk.write("b.txt", "while closed\n");
    let (recorder, known) = Recorder::open(&desk.home, "s", "claude", &desk.repo).unwrap();
    assert!(known);
    let session = desk.session("s");
    assert_eq!(session.steps.iter().map(|s| s.kind).collect::<Vec<_>>(), [StepKind::Message, StepKind::Outside]);
    assert_eq!(authors(&session.steps[1]), [("b.txt", "unknown")]);
    drop(recorder);
}

#[test]
fn a_message_goes_out_exactly_once_and_its_answer_comes_back() {
    let desk = Desk::new();
    let mut recorder = desk.recorder("s");
    edit_turn(&desk, &mut recorder, "First", "one\nTWO\nthree\n");
    desk.comment("s", "Why capitals?", 2);
    desk.comment("s", "And this?", 3);
    assert_eq!(desk.send("s"), Some(2));
    assert_eq!(desk.send("s"), None);
    assert_eq!(desk.state("s"), [CommentState::Waiting; 2]);

    let message = recorder.next_message().unwrap().unwrap();
    assert_eq!(message.text, "Why capitals?\n\nsrc/a.ts:2\n> TWO\n\n---\n\nAnd this?\n\nsrc/a.ts:3\n> three");
    assert_eq!(recorder.next_message().unwrap(), None);
    recorder.turn_started(&message.text, true).unwrap();
    assert_eq!(desk.state("s"), [CommentState::Working; 2]);
    recorder.turn_ended(Ended::Answered, Some("Because.")).unwrap();
    assert_eq!(recorder.next_message().unwrap(), None);

    let session = desk.session("s");
    assert_eq!(desk.state("s"), [CommentState::Done; 2]);
    let mut answers: Vec<_> = session.comments.values().map(|c| c.answer.clone().unwrap()).collect();
    answers.sort();
    assert_eq!(answers, ["Because.", "See the answer at src/a.ts:2."]);
    // A question is a Step even when no code changed.
    let last = session.steps.last().unwrap();
    assert_eq!(
        (last.kind, last.title.as_str(), last.answer.as_deref()),
        (StepKind::FromHere, "Why capitals? (and 1 more)", Some("Because."))
    );
}

#[test]
fn nothing_waiting_is_sent_by_a_session_that_comes_back() {
    let desk = Desk::new();
    let mut recorder = desk.recorder("s");
    edit_turn(&desk, &mut recorder, "First", "one\n");
    recorder.turn_started("Busy", false).unwrap();
    desk.comment("s", "Wait for me", 0);
    desk.send("s");
    assert_eq!(recorder.next_message().unwrap(), None);
    drop(recorder);
    assert_eq!(desk.state("s"), [CommentState::NotSent]);
    let mut recorder = desk.recorder("s");
    assert_eq!(recorder.next_message().unwrap(), None);
    assert_eq!(desk.state("s"), [CommentState::NotSent]);
}

/// Sends one comment, lets `after` happen to its turn, and gives its state live and once the session is gone.
fn deliver(after: &dyn Fn(&mut Recorder)) -> (CommentState, CommentState) {
    let desk = Desk::new();
    let mut recorder = desk.recorder("s");
    edit_turn(&desk, &mut recorder, "First", "one\n");
    desk.comment("s", "Why?", 0);
    desk.send("s");
    let message = recorder.next_message().unwrap().unwrap();
    recorder.turn_started(&message.text, true).unwrap();
    after(&mut recorder);
    let live = desk.state("s")[0];
    drop(recorder);
    (live, desk.state("s")[0])
}

fn end(r: &mut Recorder, how: Ended) {
    r.turn_ended(how, Some("text")).unwrap();
}

// Outcomes are claimed only when known. Each is its own test, so they run side by side.
#[test]
fn a_stopped_turn_is_claimed_as_stopped() {
    assert_eq!(deliver(&|r| end(r, Ended::Stopped)).0, CommentState::Stopped);
}

#[test]
fn a_failed_turn_is_claimed_as_failed() {
    assert_eq!(deliver(&|r| end(r, Ended::Failed)).0, CommentState::Failed);
}

#[test]
fn a_session_that_died_in_the_middle_leaves_the_outcome_unknown() {
    assert_eq!(deliver(&|_| {}).1, CommentState::Unknown);
}

#[test]
fn typed_text_that_got_its_own_turn_never_joined_ours() {
    let queued = deliver(&|r| {
        r.typed("also this");
        end(r, Ended::Answered);
        r.turn_started("also this", false).unwrap();
    });
    assert_eq!(queued.0, CommentState::Done);
}

#[test]
fn typed_text_that_may_have_joined_our_turn_leaves_it_unknown() {
    let joined = deliver(&|r| {
        r.typed("also this");
        end(r, Ended::Answered);
        r.turn_started("something else", false).unwrap();
    });
    assert_eq!(joined.0, CommentState::Unknown);
}

#[test]
fn two_sessions_in_one_repository_do_not_take_each_others_work() {
    let desk = Desk::new();
    let (mut one, mut two) = (desk.recorder("one"), desk.recorder("two"));
    edit_turn(&desk, &mut one, "From one", "one was here\n");
    two.turn_started("From two", false).unwrap();
    desk.write("b.txt", "two\n");
    two.edited(&desk.repo.join("b.txt").to_string_lossy()).unwrap();
    two.turn_ended(Ended::Answered, None).unwrap();
    let session = desk.session("two");
    // What session one did is not "Your edits" here.
    assert_eq!(session.steps.len(), 1);
    assert_eq!(authors(&session.steps[0]), [("b.txt", "agent")]);
    assert_eq!(desk.project().sessions().unwrap().len(), 2);
}

#[test]
fn reviewed_marks_last_and_reopen_when_the_code_changes() {
    let desk = Desk::new();
    let mut recorder = desk.recorder("s");
    recorder.turn_started("Go", false).unwrap();
    desk.write("src/a.ts", "first\n");
    recorder.edited(&desk.repo.join("src/a.ts").to_string_lossy()).unwrap();
    let session = desk.session("s");
    let step = &session.steps[0];
    desk.project().set_reviewed("s", step.id, &step.files[0], true).unwrap();
    assert_eq!(desk.session("s").mark(0, 0), Mark::Reviewed);
    desk.write("src/a.ts", "second\n");
    recorder.edited(&desk.repo.join("src/a.ts").to_string_lossy()).unwrap();
    assert_eq!(desk.session("s").mark(0, 0), Mark::Reopened);
}

#[test]
fn comments_are_kept_as_typed_and_say_when_their_code_changed() {
    let desk = Desk::new();
    let mut recorder = desk.recorder("s");
    edit_turn(&desk, &mut recorder, "First", "one\nTWO\nthree\n");
    let anchor = desk.comment("s", "Half a tho", 2);
    desk.project().write_comment("s", &anchor, "TWO", "Half a thought").unwrap();
    let only = |session: Session| session.comments.into_values().next();
    assert_eq!(
        only(desk.session("s")).unwrap(),
        Comment { text: "Half a thought".into(), state: CommentState::NotSent, answer: None, original: None }
    );
    edit_turn(&desk, &mut recorder, "Second", "one\n2\nthree\n");
    assert_eq!(only(desk.session("s")).unwrap().original.as_deref(), Some("TWO"));
    desk.project().write_comment("s", &anchor, "TWO", "  ").unwrap();
    assert_eq!(only(desk.session("s")), None);
}

#[test]
fn git_changes_can_be_read_without_any_session() {
    let desk = Desk::new();
    let mut project = desk.project();
    assert!(project.uncommitted().unwrap().steps.is_empty());
    desk.write("src/a.ts", "one\nTWO\nthree\n");
    let name = if cfg!(windows) { "naïve file.txt" } else { "naïve \"file\".txt" };
    desk.write(name, "new\n");
    let session = project.uncommitted().unwrap();
    let paths: Vec<_> = session.steps[0].files.iter().map(|f| (f.path.as_str(), f.status)).collect();
    assert!(paths.contains(&("src/a.ts", "modified")));
    assert!(paths.contains(&(name, "added")));
    let nowhere = tempfile::tempdir().unwrap();
    assert!(matches!(Project::open(nowhere.path(), &desk.home), Err(Error::NotARepository)));
}

#[test]
fn a_repository_without_commits_works() {
    let desk = Desk::new();
    let fresh = desk.home.join("fresh");
    std::fs::create_dir_all(&fresh).unwrap();
    git(&fresh, &["init", "-q"]);
    std::fs::write(fresh.join("first.txt"), "hello\n").unwrap();
    assert_eq!(Project::open(&fresh, &desk.home).unwrap().uncommitted().unwrap().steps[0].files.len(), 1);
}

#[test]
fn a_window_reads_again_for_what_it_shows_and_not_for_a_heartbeat() {
    let desk = Desk::new();
    let mut recorder = desk.recorder("s");
    edit_turn(&desk, &mut recorder, "First", "one\n");
    let mut window = desk.project();
    assert!(window.changed(), "the first look reads");
    assert!(!window.changed());
    // The bridge says it is alive every 2 seconds: nothing on screen changes.
    recorder.beat().unwrap();
    assert!(!window.changed());
    desk.comment("s", "Why?", 0);
    assert!(window.changed(), "a comment is shown");
    assert!(!window.changed());
    edit_turn(&desk, &mut recorder, "Second", "two\n");
    assert!(window.changed(), "a Step is shown");
    // The session closes: it is no longer alive.
    drop(recorder);
    assert!(window.changed());
    assert!(!window.changed());
}

#[test]
fn a_lock_left_by_a_git_that_died_does_not_stop_the_recording() {
    let desk = Desk::new();
    let mut recorder = desk.recorder("s");
    let trees = desk.home.join("trees");
    let folder = std::fs::read_dir(&trees).unwrap().next().unwrap().unwrap().path();
    for entry in std::fs::read_dir(&folder).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("index-") && !name.ends_with(".lock") {
            std::fs::write(folder.join(format!("{name}.lock")), "").unwrap();
        }
    }
    edit_turn(&desk, &mut recorder, "After the crash", "changed\n");
    let session = desk.session("s");
    assert_eq!(authors(&session.steps[0]), [("src/a.ts", "agent")]);
}
