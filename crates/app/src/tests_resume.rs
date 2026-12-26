//! What the terminal is told to run after it restarts (`resume.rs`).

use crate::resume::{shown, source, words};
use crate::tests_typing::git;
use crate::worker::{Source, Worker};
use buildframe_core::Session;
use std::sync::mpsc::channel;
use std::time::Duration;

#[test]
fn the_command_told_opens_the_same_thing() {
    let recorded = Session { id: "015d-ab".into(), harness: "claude".into(), ..Default::default() };
    let loose = Session::default();
    let range = Source::Commits("main..HEAD".into());
    for (asked, session, wanted) in [
        (Source::Latest, &recorded, vec!["--session", "015d-ab"]),
        (Source::Session("older".into()), &recorded, vec!["--session", "015d-ab"]),
        (Source::Latest, &loose, vec![]),
        // The one asked for was deleted, and nothing else is recorded.
        (Source::Session("gone".into()), &loose, vec![]),
        (Source::Git, &loose, vec!["--git"]),
        (range, &loose, vec!["main..HEAD"]),
    ] {
        let shown = shown(&asked, session);
        assert_eq!(words(&shown), wanted);
        assert_eq!(source(&wanted), Some(shown));
    }
    assert_eq!(source(&["--session"]), None);
    assert_eq!(source(&["--sesion", "a"]), None);
}

#[test]
fn a_session_that_is_gone_gives_way_to_the_latest() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "base"]);
    std::fs::write(repo.join("a.txt"), "two\n").unwrap();
    let (tell, told) = channel();
    let _worker = Worker::start(repo, home, Source::Session("gone".into()), None, move |news| tell.send(news).is_ok());
    let news = told.recv_timeout(Duration::from_secs(20)).unwrap().expect("not an error");
    assert_eq!(news.session.steps[0].files[0].path, "a.txt");
}
