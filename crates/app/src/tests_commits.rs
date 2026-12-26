//! The commit picker, and where comments on commits go.

use crate::app::Focus;
use crate::shot::{press, sample};
use crate::tests::text;

#[test]
fn comments_on_commits_go_to_the_session_the_person_picks() {
    use crate::app::Picking;
    use buildframe_core::{CommentState, SessionInfo};
    let mut app = sample((100, 40));
    app.session.harness.clear();
    let info = |id: &str, open| SessionInfo {
        id: id.into(),
        harness: "claude".into(),
        title: format!("Work in {id}"),
        pinned: false,
        steps: 1,
        last: 0,
        open,
    };
    app.sessions = vec![info("closed", false)];
    press(&mut app, "s");
    assert!(app.notice.as_deref().unwrap().starts_with("No session is open"));
    app.sessions = vec![info("a", true), info("closed", false), info("b", true)];
    press(&mut app, "s");
    assert_eq!((app.focus, &app.picking), (Focus::Menu, &Picking::Target));
    assert!(text(&app).contains("Send to which session?"));
    press(&mut app, "in b<enter>");
    assert_eq!(app.session.unsent(), 0);
    assert!(app.session.comments.values().any(|c| c.state == CommentState::Waiting));
}

fn a_commit(id: &str, title: &str, author: &str) -> buildframe_core::Commit {
    let mut found = buildframe_core::Commit::default();
    (found.id, found.title, found.author, found.at) =
        (id.repeat(40 / id.len()), title.into(), author.into(), 1_797_880_000_000);
    found
}

#[test]
fn the_picker_says_what_it_searches_and_shows_a_range_whole() {
    use crate::app::Picking;
    let mut app = sample((120, 40));
    let list = vec![
        a_commit("aa", "Fix the login", "Ana"),
        a_commit("bb", "Rate limits", "Ben"),
        a_commit("cc", "First page", "Ana"),
    ];
    crate::menu::open(&mut app, Picking::Commits(list, None));
    let screen = text(&app);
    assert!(screen.contains("Find a commit by words in its message, its author, or its number."));
    assert!(screen.contains("Number") && screen.contains("Message") && screen.contains("Author"));
    press(&mut app, "ben");
    assert!(text(&app).contains("1 of 3 commits matches."));
    press(&mut app, "<esc>");
    crate::menu::open(&mut app, Picking::Commits(app_list(), None));
    press(&mut app, "<tab><down><down>");
    let screen = text(&app);
    assert!(screen.contains("A range of 3 commits, from cccccccc to aaaaaaaa."), "{screen}");
    assert!(
        screen.contains("review these 3 commits") && screen.contains("┬ aaaaaaaa") && screen.contains("┴ cccccccc")
    );
    press(&mut app, "<enter>");
    let wanted = format!("{}^..{}", "cc".repeat(20), "aa".repeat(20));
    assert_eq!(app.ask, Some(crate::app::Ask::Show(crate::worker::Source::Commits(wanted))));
}

fn app_list() -> Vec<buildframe_core::Commit> {
    vec![
        a_commit("aa", "Fix the login", "Ana"),
        a_commit("bb", "Rate limits", "Ben"),
        a_commit("cc", "First page", "Ana"),
    ]
}

#[test]
fn a_session_is_deleted_only_on_the_second_ask_and_never_while_recording() {
    use crate::app::Picking;
    use buildframe_core::SessionInfo;
    use opentui::input::{KeyCode, KeyEvent, Modifiers};
    let mut app = sample((110, 40));
    let info = |id: &str, open| SessionInfo {
        id: id.into(),
        harness: "claude".into(),
        title: format!("Work in {id}"),
        last: 0,
        open,
        pinned: false,
        steps: 2,
    };
    app.sessions = vec![info("live", true), info("old", false)];
    crate::menu::open(&mut app, Picking::Sessions);
    let control =
        |app: &mut crate::app::App, c| crate::input::key(app, KeyEvent::new(KeyCode::Char(c), Modifiers::CTRL));
    control(&mut app, 'd');
    assert!(text(&app).contains("still being recorded"));
    control(&mut app, 'p');
    assert!(app.sessions[0].pinned && text(&app).contains("recording, pinned"));
    press(&mut app, "<down>");
    control(&mut app, 'd');
    assert!(text(&app).contains("Ctrl+D again deletes \"Work in old\" for good, comments included."));
    assert_eq!(app.sessions.len(), 2);
    control(&mut app, 'd');
    assert_eq!(app.sessions.len(), 1);
}
