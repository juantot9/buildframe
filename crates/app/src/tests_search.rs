//! Finding words in the code (`search.rs`).

use crate::app::{App, Focus};
use crate::config::Setting;
use crate::search::matches;
use crate::shot::{frame, press, sample};
use crate::tests::{ALL_SIZES, set, text};
use buildframe_core::Place;
use opentui::style::Attributes;

fn found(app: &App) -> Vec<Place> {
    app.search.as_ref().map(|s| s.found.clone()).unwrap_or_default()
}

#[test]
fn matches_are_found_in_any_case_and_script() {
    assert_eq!(matches("Limit limit LIMITER", "limit"), [(0, 5), (6, 11), (12, 17)]);
    assert_eq!(matches("aaaa", "aa"), [(0, 2), (2, 4)]);
    assert_eq!(matches("  é = Ñandú; ñandú", "ÑAN"), [(6, 9), (13, 16)]);
    assert_eq!(matches("anything", " "), []);
    assert_eq!(matches("ab", "abc"), []);
}

#[test]
fn a_search_goes_through_every_match_and_ends() {
    let mut app = sample((130, 40));
    press(&mut app, "<find>limiter");
    let all = found(&app);
    assert!(all.len() > 3 && all.is_sorted());
    assert!(all.iter().all(|p| app.session.line(*p).unwrap().text.to_lowercase().contains("limiter")));
    assert!(text(&app).contains(&format!("{} lines in", all.len())));
    // The list starts at the nearest one after the line being read.
    let nearest = all.iter().find(|p| **p >= app.cursor).unwrap();
    press(&mut app, "<enter>");
    assert_eq!((app.focus, app.cursor), (Focus::Reader, *nearest));

    let first = app.cursor;
    let mut visited = vec![first];
    loop {
        press(&mut app, "n");
        let rows = app.page().rows();
        let row = App::row_of(&rows, app.cursor) as i32 - app.top(&rows);
        assert!((0..app.geometry().reader.height as i32).contains(&row), "in view");
        if app.cursor == first {
            break;
        }
        visited.push(app.cursor);
    }
    visited.sort();
    assert_eq!(visited, all);
    press(&mut app, "np");
    assert_eq!(app.cursor, first);
    assert!(text(&app).contains(&format!("of {}", all.len())));

    press(&mut app, "<esc>");
    assert!(app.search.is_none());
    press(&mut app, "n");
    assert!(app.cursor > first && app.cursor.line == 0, "n is the next change again");
}

#[test]
fn what_was_found_is_marked_on_the_page_even_where_it_wraps() {
    for (size, diff) in [((60, 30), "inline"), ((130, 40), "inline"), ((190, 50), "side by side")] {
        let mut app = sample(size);
        set(&mut app, Setting::Diff, diff);
        press(&mut app, "<find>limiter<enter>");
        let buffer = frame(&app);
        let g = app.geometry().reader;
        let cells = (g.y..g.bottom()).flat_map(|y| (g.x..g.right()).map(move |x| (x, y)));
        let marked = cells.filter(|at| buffer[*at].attributes.contains(Attributes::INVERSE));
        // The cursor's number is inverse too in this theme.
        let marked: String = marked.map(|at| buffer[at].symbol().to_string()).collect();
        assert!(marked.to_lowercase().contains("limiter"), "{size:?} {diff}: {marked}");
    }
}

#[test]
fn nothing_found_changes_nothing() {
    let mut app = sample((100, 40));
    let before = app.cursor;
    press(&mut app, "<find>zzzz");
    assert!(text(&app).contains("No line has that."));
    press(&mut app, "<enter>");
    assert_eq!((app.cursor, app.search.is_none()), (before, true));
    press(&mut app, "<find>limiter<esc>");
    assert_eq!((app.cursor, app.focus, app.search.is_none()), (before, Focus::Reader, true));
}

#[test]
fn the_window_fits_every_size_and_reviewed_files_stay_hidden() {
    for size in ALL_SIZES {
        let mut app = sample(size);
        press(&mut app, "<find>e<down><down><end>");
        frame(&app);
    }
    let mut app = sample((100, 40));
    set(&mut app, Setting::Show, "only what is left");
    press(&mut app, "<find>e");
    assert!(!found(&app).is_empty());
    assert!(found(&app).iter().all(|p| !app.session.is_reviewed(p.step, p.file)));
}

#[test]
fn a_letter_typed_in_a_huge_session_is_quick() {
    let mut app = sample((190, 50));
    let start = std::time::Instant::now();
    press(&mut app, "<find>e");
    frame(&app);
    println!("one letter: {:?}, {} lines", start.elapsed(), found(&app).len());
    assert!(start.elapsed().as_millis() < 100);
}
