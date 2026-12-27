//! The Steps list stays short by itself: older Steps behind one row, big Steps as folders. And the
//! colours of sizes.

use crate::app::App;
use crate::panel::{Item, choose, items};
use crate::samples;
use crate::shot::{press, sample};
use crate::tests::text;
use buildframe_core::{FileChange, Place};

fn steps(app: &App) -> Vec<usize> {
    items(app).into_iter().filter_map(|i| if let Item::Step(s) = i { Some(s) } else { None }).collect()
}

/// The sample, with these files in its latest Step.
fn with_files(paths: &[String]) -> App {
    let mut app = sample((130, 60));
    let mut session = app.session.clone();
    session.comments.clear();
    session.marks.clear();
    let one = session.steps[5].files[3].clone();
    session.steps[5].files = paths.iter().map(|p| FileChange { path: p.clone(), ..one.clone() }).collect();
    app.open(session);
    app
}

#[test]
fn older_steps_wait_behind_one_row() {
    for size in [(60, 30), (130, 40)] {
        let mut app = sample(size);
        press(&mut app, "<tab>");
        assert_eq!((items(&app)[0].clone(), steps(&app)), (Item::Earlier, vec![2, 3, 4, 5]));
        assert!(text(&app).contains("▸ 2 more"), "{}", text(&app));
        press(&mut app, "g<enter>");
        assert_eq!((app.panel_at, steps(&app)), (0, vec![0, 1, 2, 3, 4, 5]));
        assert!(text(&app).contains("▾ fewer"));
        press(&mut app, "<enter>");
        assert_eq!(steps(&app), [2, 3, 4, 5]);
        // Reading an older one gives it its own place, and the rest fold again. Here that leaves one
        // too many, which is listed: a row for it alone would save nothing.
        press(&mut app, "<enter>j<enter>");
        assert_eq!((app.cursor.step, steps(&app)), (0, vec![0, 1, 2, 3, 4, 5]));
        // Finding still looks everywhere.
        press(&mut app, "/merge");
        assert_eq!(steps(&app), [2]);
    }
}

#[test]
fn a_new_step_folds_the_old_one_but_never_the_one_being_read() {
    let mut app = sample((130, 40));
    press(&mut app, "]<down>");
    let line = app.session.line(app.cursor).cloned();
    app.refresh(samples::working(1));
    assert_eq!(steps(&app), [2, 3, 4, 5, 6]);
    assert_eq!(app.session.line(app.cursor).cloned(), line);
    press(&mut app, "l");
    assert_eq!(steps(&app), [3, 4, 5, 6]);
}

#[test]
fn the_list_stays_on_its_row_when_the_agent_starts_something_new() {
    let mut app = sample((130, 40));
    press(&mut app, "<tab>G");
    let on = items(&app)[app.panel_at].clone();
    app.refresh(samples::working(1));
    assert_eq!(items(&app)[app.panel_at], on);
}

#[test]
fn a_short_message_is_listed_with_the_file_it_changed_most() {
    let mut app = sample((130, 40));
    let mut session = app.session.clone();
    session.steps[2].title = "yes do it".into();
    let mut small = session.steps[5].files[3].clone();
    small.path = "src/small.ts".into();
    let mut big = session.steps[5].files[0].clone();
    big.path = "src/main_one.ts".into();
    session.steps[2].files = vec![small, big];
    app.open(session);
    let screen = text(&app);
    assert!(screen.contains("yes do it · main_one.ts"), "{screen}");
    // A message that says what it is about stays alone, and so do the user's own edits.
    app.cursor = Place::start(2, 0);
    app.earlier_open = true;
    let screen = text(&app);
    assert!(!screen.contains("came from ·") && !screen.contains("Your edits ·"), "{screen}");
}

#[test]
fn commits_are_all_listed() {
    let mut app = sample((130, 40));
    app.session.harness.clear();
    assert_eq!(steps(&app).len(), 6);
}

#[test]
fn a_big_step_takes_few_rows_and_every_file_can_be_reached() {
    let mut paths: Vec<String> = Vec::new();
    for folder in 0..11 {
        for file in 0..=folder {
            paths.push(format!("area{folder:02}/src/deep/f{file}.ts"));
        }
    }
    paths.push("README.md".into());
    let mut app = with_files(&paths);
    let rows = |app: &App| items(app).into_iter().filter(|i| !matches!(i, Item::Step(_) | Item::Earlier)).count();
    assert_eq!(rows(&app), 8);
    press(&mut app, "<tab>");
    let screen = text(&app);
    // A folder that only holds a folder is joined with it, and the smallest wait behind the last row.
    assert!(screen.contains("▸ area10/src/deep") && screen.contains("▸ 5 more folders"), "{screen}");
    // The file being read is in a folder that is not shown, so the last row stands for it.
    assert_eq!(items(&app)[app.panel_at], Item::More(5, 5));
    press(&mut app, "<enter>");
    assert_eq!(rows(&app), 13);
    let mut seen = Vec::new();
    for item in items(&app) {
        if let Item::Folder(..) = &item {
            choose(&mut app, item);
        }
    }
    for item in items(&app) {
        if let Item::File(_, file) = item {
            seen.push(file);
        }
    }
    seen.sort();
    assert_eq!(seen, (0..paths.len()).collect::<Vec<_>>());
    // Opening rows never moves what is being read.
    assert_eq!(app.cursor, Place::start(5, 0));
}

#[test]
fn folders_open_one_level_at_a_time_and_are_marked_whole() {
    let mut paths: Vec<String> = (0..9).map(|n| format!("app/src/a{n}.ts")).collect();
    paths.extend((0..5).map(|n| format!("app/src/views/v{n}.ts")));
    paths.push("app/test/one.ts".into());
    paths.push("app/srcs/near.ts".into());
    let mut app = with_files(&paths);
    let folder = |name: &str| Item::Folder(5, name.into());
    // Everything is in app, so the list starts inside it.
    assert_eq!(items(&app)[5..], [folder("app/src"), folder("app/test"), folder("app/srcs")]);
    choose(&mut app, folder("app/src"));
    let shown = items(&app);
    assert!(shown.contains(&folder("app/src/views")) && !shown.contains(&Item::File(5, 9)));
    press(&mut app, "<tab>");
    app.panel_at = items(&app).iter().position(|i| *i == folder("app/src")).unwrap();
    press(&mut app, " ");
    assert_eq!(app.session.left_in(5), 2);
}

#[test]
fn a_folder_after_the_top_folder_is_not_inside_it() {
    let mut paths = vec![".gitignore".to_string()];
    paths.extend((0..9).map(|n| format!("crates/a{n}.rs")));
    paths.extend((0..9).map(|n| format!("docs/b{n}.md")));
    let mut app = with_files(&paths);
    let screen = text(&app);
    assert!(screen.contains("▸ top folder") && screen.contains("▸ crates"), "{screen}");
    choose(&mut app, Item::Folder(5, "top folder".into()));
    let screen = text(&app);
    assert!(screen.contains("▾ top folder") && screen.contains("▸ crates"), "{screen}");
}
#[test]
fn sizes_wear_the_colours_of_their_lines() {
    let app = sample((130, 40));
    let t = app.theme();
    let spans = crate::tint::sizes(&t, t.quiet(), "9 files  +79 −14 · +0 −x");
    let seen: Vec<_> = spans.iter().map(|(text, style)| (text.as_str(), style.fg)).collect();
    let quiet = t.quiet().fg;
    assert_eq!(seen, [("9 files  ", quiet), ("+79 ", Some(t.p.plus)), ("−14 ", Some(t.p.minus)), ("· +0 −x", quiet)]);
}
