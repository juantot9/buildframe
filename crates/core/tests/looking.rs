//! Which changes the person has looked at (`look.rs`).

use buildframe_core::*;
use std::path::Path;
use std::process::Command;

fn git(repo: &Path, args: &[&str]) {
    let settings = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    assert!(Command::new("git").arg("-C").arg(repo).args(settings).args(args).status().unwrap().success());
}

#[test]
fn a_change_is_known_by_what_it_does_and_forgotten_with_its_session() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, home) = (dir.path().join("repo"), dir.path().join("home"));
    std::fs::create_dir(&repo).unwrap();
    let text = |changes: &[(usize, &str)]| {
        let line = |n| changes.iter().find(|c| c.0 == n).map_or(format!("{n}\n"), |c| format!("{}\n", c.1));
        (1..80).map(line).collect::<String>()
    };
    git(&repo, &["init", "-q"]);
    std::fs::write(repo.join("a.txt"), text(&[])).unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "base"]);

    let mut recorder = Recorder::open(&home, "s", "claude", &repo).unwrap().0;
    let mut project = Project::open(&repo, &home).unwrap();
    recorder.turn_started("Change it", false).unwrap();
    // All in one turn, which is one Step.
    let mut write = |changes: &[(usize, &str)]| {
        std::fs::write(repo.join("a.txt"), text(changes)).unwrap();
        recorder.edited(&repo.join("a.txt").to_string_lossy()).unwrap();
        let session = Project::open(&repo, &home).unwrap().session("s").unwrap();
        session.change_keys().into_iter().map(|(_, key)| key).collect::<Vec<i64>>()
    };
    let one = write(&[(60, "sixty")]);
    assert!(project.looked_at("s", &one).unwrap().contains(&one[0]), "nothing is new the first time");

    // An edit above moves it down, and it stays the same change.
    let two = write(&[(5, "five\nand a half"), (60, "sixty")]);
    assert_eq!(two[1], one[0]);
    let known = project.looked_at("s", &two).unwrap();
    assert!(!known.contains(&two[0]) && known.contains(&two[1]));
    project.look_at("s", &two).unwrap();
    assert!(project.looked_at("s", &two).unwrap().contains(&two[0]));

    // Edited again, it is new again; what it was before is not kept.
    let three = write(&[(5, "FIVE"), (60, "sixty")]);
    assert!(!project.looked_at("s", &three).unwrap().contains(&three[0]));
    assert!(!project.looked_at("s", &three).unwrap().contains(&two[0]));

    recorder.turn_ended(Ended::Answered, None).unwrap();
    drop(recorder);
    project.delete("s").unwrap();
    assert!(project.looked_at("s", &three).unwrap().contains(&three[0]), "as if never opened");
}
