//! The bridge as an adapter meets it: a program that reads and writes lines.

use buildframe_core::{CommentState, Place, Project, Session};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, PipeWriter, Write, pipe};
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

struct Adapter {
    dir: tempfile::TempDir,
    to: Option<PipeWriter>,
    from: Receiver<Value>,
    running: Option<std::thread::JoinHandle<()>>,
}

impl Adapter {
    fn new() -> Adapter {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let ((input, to), (from, output)) = (pipe().unwrap(), pipe().unwrap());
        let running = std::thread::spawn(move || buildframe_bridge::run(BufReader::new(input), output, &home).unwrap());
        let (said, received) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(from).lines() {
                if said.send(serde_json::from_str(&line.unwrap()).unwrap()).is_err() {
                    break;
                }
            }
        });
        Adapter { dir, to: Some(to), from: received, running: Some(running) }
    }
    fn repo(&self) -> PathBuf {
        let repo = self.dir.path().join("repo");
        if !repo.exists() {
            std::fs::create_dir(&repo).unwrap();
            assert!(Command::new("git").arg("-C").arg(&repo).args(["init", "-q"]).status().unwrap().success());
            std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        }
        repo
    }
    fn tell(&mut self, value: Value) {
        writeln!(self.to.as_mut().unwrap(), "{value}").unwrap();
    }
    fn hear(&mut self) -> Value {
        self.from.recv_timeout(Duration::from_secs(10)).expect("the bridge did not answer")
    }
    fn project(&self) -> Project {
        Project::open(&self.repo(), &self.dir.path().join("home")).unwrap()
    }
    fn wait_for(&self, ready: impl Fn(&Session) -> bool) -> Session {
        let mut project = self.project();
        for _ in 0..500 {
            // The session is saved a moment after `hello`, and grows as the bridge hears more.
            match project.session("s") {
                Ok(session) if ready(&session) => return session,
                _ => std::thread::sleep(Duration::from_millis(20)),
            }
        }
        panic!("it never came: {:#?}", project.session("s").unwrap().steps);
    }
    fn close(&mut self) {
        self.to = None;
        self.running.take().unwrap().join().unwrap();
    }
}

#[test]
fn a_whole_session_over_lines() {
    let mut adapter = Adapter::new();
    let repo = adapter.repo();
    adapter.tell(json!({ "type": "hello", "harness": "claude", "session": "s", "cwd": repo, "protocol": 1 }));
    // An adapter newer than this bridge can tell, and say so.
    assert_eq!(adapter.hear(), json!({ "type": "ready", "known": false, "protocol": 3 }));
    adapter.tell(json!({ "type": "turn-start", "id": 6, "text": "Change it" }));
    // Once the turn's first picture is taken, the agent may edit at once.
    assert_eq!(adapter.hear(), json!({ "type": "go", "id": 6 }));
    std::fs::write(repo.join("a.txt"), "two\n").unwrap();
    adapter.tell(json!({ "type": "edited", "path": repo.join("a.txt") }));
    adapter.tell(json!({ "type": "something-newer", "than": "us" }));
    adapter.tell(json!({ "type": "shell-start", "id": 7, "command": "make" }));
    assert_eq!(adapter.hear(), json!({ "type": "go", "id": 7 }));
    std::fs::write(repo.join("made.txt"), "x\n").unwrap();
    adapter.tell(json!({ "type": "shell-end" }));

    // Written and sent while the agent works, so it waits for the turn to end.
    let session = adapter.wait_for(|session| session.steps[0].files.len() == 2);
    let mut project = adapter.project();
    let place = Place { line: 1, ..Place::default() };
    project.write_comment("s", &session.anchor(place).unwrap(), "two", "Why two?").unwrap();
    project.send(&session, "s").unwrap();
    adapter.tell(json!({ "type": "turn-end", "reason": "answer" }));
    let message = adapter.hear();
    assert_eq!(message["type"], "submit");
    assert_eq!(message["text"], "Why two?\n\na.txt:1\n> two");

    adapter.tell(json!({ "type": "turn-start", "text": message["text"] }));
    adapter.tell(json!({ "type": "turn-end", "reason": "answer", "answer": "Two is better." }));
    adapter.close();
    let session = project.session("s").unwrap();
    let comment = &session.comments[&place];
    assert_eq!((comment.state, comment.answer.as_deref()), (CommentState::Done, Some("Two is better.")));
    let authors: Vec<_> = session.steps[0].files.iter().map(|f| f.author.short()).collect();
    assert_eq!(authors, ["agent", "shell"]);
    assert!(!session.open);
}

#[test]
fn edits_that_run_at_once_all_belong_to_the_agent() {
    let mut adapter = Adapter::new();
    let repo = adapter.repo();
    adapter.tell(json!({ "type": "hello", "harness": "pi", "session": "s", "cwd": repo, "protocol": 2 }));
    assert_eq!(adapter.hear()["type"], "ready");
    adapter.tell(json!({ "type": "turn-start", "id": 1, "text": "Change both" }));
    assert_eq!(adapter.hear()["type"], "go");
    // Both are written before the first is reported.
    std::fs::write(repo.join("a.txt"), "two\n").unwrap();
    std::fs::write(repo.join("b.txt"), "new\n").unwrap();
    std::fs::write(repo.join("c.txt"), "from nobody we know\n").unwrap();
    adapter.tell(json!({ "type": "edited", "paths": [repo.join("a.txt"), repo.join("b.txt")] }));
    adapter.tell(json!({ "type": "edited", "paths": [repo.join("b.txt")] }));
    adapter.tell(json!({ "type": "turn-end", "reason": "answer" }));
    adapter.close();
    let session = adapter.project().session("s").unwrap();
    let authors: Vec<_> = session.steps[0].files.iter().map(|f| f.author.short()).collect();
    assert_eq!(authors, ["agent", "agent", "unknown"]);
}

fn confirmed_adapter() -> (Adapter, PathBuf) {
    let mut adapter = Adapter::new();
    let repo = adapter.repo();
    adapter.tell(json!({ "type": "hello", "harness": "pi", "session": "s", "cwd": repo, "protocol": 3 }));
    assert_eq!(adapter.hear()["type"], "ready");
    (adapter, repo)
}

#[test]
fn only_a_picture_taken_while_the_adapter_waited_gets_credited_to_the_person() {
    for waited in [true, false] {
        let (mut adapter, repo) = confirmed_adapter();
        std::fs::write(repo.join("a.txt"), "already on disk\n").unwrap();
        adapter.tell(json!({ "type": "turn-start", "id": 1, "text": "Change it" }));
        if !waited {
            // Its deadline passed before it read go; no real timer is needed for this test.
            adapter.tell(json!({ "type": "turn-released", "id": 1, "waited": false }));
        }
        assert_eq!(adapter.hear(), json!({ "type": "go", "id": 1 }));
        if waited {
            adapter.tell(json!({ "type": "turn-released", "id": 1, "waited": true }));
        } else {
            assert_eq!(adapter.hear()["type"], "notice");
        }
        std::fs::write(repo.join("b.txt"), "after the picture\n").unwrap();
        adapter.tell(json!({ "type": "edited", "path": "b.txt" }));
        adapter.tell(json!({ "type": "turn-end", "reason": "answer" }));
        adapter.close();
        let session = adapter.project().session("s").unwrap();
        let steps: Vec<_> = session.steps.iter().map(|s| s.title.as_str()).collect();
        let authors: Vec<_> = session.steps.iter().flat_map(|s| &s.files).map(|f| f.author.short()).collect();
        if waited {
            assert_eq!(steps, ["Your edits", "Change it"]);
            assert_eq!(authors, ["you", "agent"]);
        } else {
            assert_eq!(steps, ["Change it"]);
            assert_eq!(authors, ["unknown", "agent"]);
        }
    }
}

#[test]
fn failed_pictures_do_not_drop_the_turn_or_its_answer() {
    let (mut adapter, repo) = confirmed_adapter();
    adapter.tell(json!({ "type": "turn-start", "id": 1, "text": "Change it" }));
    assert_eq!(adapter.hear()["type"], "go");
    adapter.tell(json!({ "type": "turn-released", "id": 1, "waited": true }));
    std::fs::write(repo.join("a.txt"), "two\n").unwrap();
    adapter.tell(json!({ "type": "edited", "path": "a.txt" }));
    let session = adapter.wait_for(|s| s.steps.first().is_some_and(|step| !step.files.is_empty()));
    let place = Place { line: 1, ..Place::default() };
    let mut project = adapter.project();
    project.write_comment("s", &session.anchor(place).unwrap(), "two", "Why two?").unwrap();
    project.send(&session, "s").unwrap();
    adapter.tell(json!({ "type": "turn-end", "reason": "answer" }));
    let message = adapter.hear();
    assert_eq!(message["type"], "submit");

    let config = repo.join(".git/config");
    let good = std::fs::read(&config).unwrap();
    std::fs::write(&config, "[broken\n").unwrap();
    adapter.tell(json!({ "type": "turn-start", "id": 2, "text": message["text"] }));
    assert_eq!(adapter.hear()["type"], "notice");
    assert_eq!(adapter.hear(), json!({ "type": "go", "id": 2 }));
    adapter.tell(json!({ "type": "turn-released", "id": 2, "waited": true }));
    std::fs::write(&config, &good).unwrap();
    std::fs::write(repo.join("b.txt"), "during the gap\n").unwrap();
    adapter.tell(json!({ "type": "edited", "path": "b.txt" }));
    adapter.wait_for(|s| s.steps.get(1).is_some_and(|step| !step.files.is_empty()));

    std::fs::write(&config, "[broken\n").unwrap();
    adapter.tell(json!({ "type": "turn-end", "reason": "answer", "answer": "Two is better." }));
    assert_eq!(adapter.hear()["type"], "notice");
    std::fs::write(&config, good).unwrap();
    adapter.close();

    let session = project.session("s").unwrap();
    let comment = &session.comments[&place];
    assert_eq!((comment.state, comment.answer.as_deref()), (CommentState::Done, Some("Two is better.")));
    assert_eq!(session.steps.len(), 2);
    assert_eq!(session.steps[1].files[0].author.short(), "unknown");
}

#[test]
fn an_adapter_from_before_the_protocol_number_still_records() {
    let mut adapter = Adapter::new();
    let repo = adapter.repo();
    adapter.tell(json!({ "type": "hello", "harness": "claude", "session": "s", "cwd": repo }));
    assert_eq!(adapter.hear()["type"], "ready");
    // It sends no id with turn-start and waits for no go.
    adapter.tell(json!({ "type": "turn-start", "text": "Change it" }));
    adapter.wait_for(|session| !session.steps.is_empty());
    std::fs::write(repo.join("a.txt"), "two\n").unwrap();
    adapter.tell(json!({ "type": "edited", "path": repo.join("a.txt") }));
    adapter.tell(json!({ "type": "turn-end", "reason": "answer" }));
    adapter.close();
    let rest: Vec<Value> = adapter.from.iter().collect();
    assert!(rest.iter().all(|said| said["type"] != "go"), "a go it never asked for: {rest:?}");
    let session = adapter.project().session("s").unwrap();
    assert_eq!(session.steps[0].files[0].author.short(), "agent");
}

#[test]
fn it_says_why_it_cannot_record() {
    let mut adapter = Adapter::new();
    let nowhere = adapter.dir.path().to_path_buf();
    adapter.tell(json!({ "type": "hello", "harness": "claude", "session": "s", "cwd": nowhere }));
    let said = adapter.hear();
    assert_eq!(said["type"], "problem");
    assert!(said["why"].as_str().unwrap().contains("not inside a Git repository"));
}
