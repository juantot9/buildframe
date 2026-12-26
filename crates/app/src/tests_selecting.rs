//! Selecting code with the mouse (`selecting.rs`).

use crate::app::{App, Ask};
use crate::config::Setting;
use crate::doc::Body;
use crate::shot::{frame, press, sample};
use crate::tests::{ALL_SIZES, set};
use crate::{input, samples, view};
use buildframe_core::{LineKind, Place};
use opentui::input::{Modifiers, MouseButton::Left, MouseEvent, MouseEventKind};
use opentui::style::Attributes;

fn mouse(app: &mut App, kind: MouseEventKind, (x, y): (u16, u16)) {
    let hits = view::draw(app, &mut crate::canvas::Buffer::empty(app.size));
    input::mouse(app, MouseEvent { kind, x, y, modifiers: Modifiers::NONE }, &hits);
}

fn drag(app: &mut App, from: (u16, u16), to: (u16, u16)) -> Option<String> {
    mouse(app, MouseEventKind::Down(Left), from);
    mouse(app, MouseEventKind::Drag(Left), to);
    mouse(app, MouseEventKind::Up(Left), to);
    copied(app)
}

fn copied(app: &mut App) -> Option<String> {
    match app.ask.take() {
        Some(Ask::Copy(text)) => Some(text),
        _ => None,
    }
}

/// Where a line of code is on screen: its first row, and the column its code starts at.
fn cell(app: &App, place: Place) -> (u16, u16) {
    let (rows, g) = (app.rows(), app.geometry());
    let row = App::row_of(&rows, place);
    let new = matches!(&rows[row].body, Body::Split(..)) && rows[row].place == Some(place);
    let x = g.reader.x + if new { g.reader.width / 2 } else { 0 } + crate::doc::GUTTER as u16;
    (x, g.reader.y + (row - app.first_shown(&rows)) as u16)
}

fn source(app: &App, places: impl Iterator<Item = Place>, side: impl Fn(LineKind) -> bool) -> String {
    let lines = places.filter_map(|p| app.session.line(p)).filter(|l| side(l.kind));
    lines.map(|l| l.text.clone()).collect::<Vec<_>>().join("\n")
}

/// The Step with everything in it, at its second file.
fn reading(size: (u16, u16), diff: &str) -> App {
    let mut app = sample(size);
    set(&mut app, Setting::Diff, diff);
    set(&mut app, Setting::Motion, "instant");
    app.cursor = Place::start(5, 1);
    app.show_start();
    app
}

#[test]
fn a_drag_copies_the_source_and_not_the_screen() {
    // From wide to narrow, where lines wrap.
    for size in ALL_SIZES.into_iter().filter(|s| s.1 >= 12) {
        for long in ["wrap", "cut off"] {
            let mut app = reading(size, "inline");
            if !app.config.is(Setting::LongLines, long) {
                app.config.turn(Setting::LongLines, 1);
            }
            let first = app.cursor;
            let g = app.geometry().reader;
            let (_, y) = cell(&app, first);
            let rows = app.rows();
            let mut end = (g.bottom() - 1).min(y + 7);
            while !matches!(rows[app.first_shown(&rows) + (end - g.y) as usize].body, Body::Code(_)) {
                end -= 1;
            }
            let last = &rows[app.first_shown(&rows) + (end - g.y) as usize];
            let Body::Code(code) = &last.body else { unreachable!() };
            if !code.last || last.place.unwrap().change != first.change {
                continue;
            }
            let places = (first.line..=last.place.unwrap().line).map(|line| Place { line, ..first });
            let wanted = source(&app, places, |_| true);
            let start = cell(&app, first);
            assert_eq!(drag(&mut app, start, (g.right() - 1, end)), Some(wanted.clone()), "{size:?} {long}");
            // The other way round, from the end of the text.
            assert_eq!(drag(&mut app, (g.right() - 1, end), start), Some(wanted), "{size:?} {long}, backwards");
        }
    }
}

#[test]
fn a_part_of_a_wrapped_line_comes_without_its_wraps() {
    let mut app = reading((60, 30), "inline");
    let rows = app.rows();
    let wrapped = rows.iter().position(|r| matches!(&r.body, Body::Code(c) if c.from > 0)).expect("a long line");
    let place = rows[wrapped].place.unwrap();
    app.cursor = place;
    app.screen_row = 5;
    let (x, y) = cell(&app, place);
    let text = app.session.line(place).unwrap().text.clone();
    let Body::Code(second) = &rows[wrapped].body else { unreachable!() };
    let indent: usize = second.pieces[0].text.chars().count();
    // From the fifth character to the third one of the second row.
    let to = (x + indent as u16 + 2, y + 1);
    let wanted: String = text.chars().take(second.from + 3).skip(4).collect();
    assert_eq!(drag(&mut app, (x + 4, y), to), Some(wanted));
}

#[test]
fn side_by_side_only_the_side_under_the_pointer_is_selected() {
    let mut app = reading((190, 50), "side by side");
    let rows = app.rows();
    let both = rows.iter().find(|r| matches!(&r.body, Body::Split(Some(_), Some(_))) && r.other.is_some());
    let (new, old) = both.map(|r| (r.place.unwrap(), r.other.unwrap())).expect("a replaced line");
    app.cursor = new;
    app.screen_row = 10;
    let lines = app.session.steps[new.step].files[new.file].changes[new.change].lines.len();
    let places = || (0..lines).map(|line| Place { line, ..new });
    let first = Place { line: 0, ..new };
    let (old_x, y) = (app.geometry().reader.x + crate::doc::GUTTER as u16, cell(&app, first).1);
    let below = rows.iter().rposition(|r| r.starts && r.in_change(&new)).unwrap() - app.first_shown(&rows);
    let end = app.geometry().reader.y + below as u16;
    let half = app.geometry().reader.width / 2;
    let olds = source(&app, places(), |k| k != LineKind::Added);
    let news = source(&app, places(), |k| k != LineKind::Removed);
    assert!(app.session.line(old).unwrap().kind == LineKind::Removed && olds != news);
    assert_eq!(drag(&mut app, (old_x, y), (old_x + half - 15, end)), Some(olds));
    assert_eq!(drag(&mut app, (old_x + half, y), (old_x + 2 * half - 15, end)), Some(news));
}

#[test]
fn a_click_selects_nothing_two_a_word_and_three_the_line() {
    let mut app = reading((100, 40), "inline");
    let place = app.cursor;
    let text = app.session.line(place).unwrap().text.clone();
    let start = text.chars().position(char::is_alphabetic).unwrap();
    let word: String = text.chars().skip(start).take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    let (x, y) = cell(&app, place);
    let at = (x + start as u16, y);
    let mut click = || {
        mouse(&mut app, MouseEventKind::Down(Left), at);
        mouse(&mut app, MouseEventKind::Up(Left), at);
        copied(&mut app)
    };
    assert_eq!([click(), click(), click(), click()], [None, Some(word), Some(text), None]);
}

#[test]
fn a_selection_stays_on_its_text_when_changes_arrive_or_the_page_scrolls() {
    let mut app = sample((100, 40));
    app.open(samples::working(0));
    let (x, y) = cell(&app, app.cursor);
    let shown = |app: &App| {
        let buffer = frame(app);
        let marked = |at: &(u16, u16)| buffer[*at].attributes.contains(Attributes::INVERSE);
        let cells = (0..app.size.1).flat_map(|y| (x..app.size.0).map(move |x| (x, y)));
        cells.filter(marked).map(|at| buffer[at].symbol().to_string()).collect::<String>()
    };
    let text = drag(&mut app, (x, y), (x + 3, y)).unwrap();
    assert_eq!(shown(&app), text);
    app.refresh(samples::working(1));
    assert_eq!(shown(&app), text);
    app.scroll(1);
    assert_eq!(shown(&app), text);
    press(&mut app, "<down>");
    assert_eq!(shown(&app), "", "a key ends it");
}

#[test]
fn nothing_is_selected_through_a_window_or_from_outside_the_code() {
    for keys in ["?", ",", "o"] {
        let mut app = reading((100, 40), "inline");
        let (x, y) = cell(&app, app.cursor);
        press(&mut app, keys);
        assert_eq!(drag(&mut app, (x, y), (x + 9, y)), None, "{keys}");
    }
    let mut app = reading((100, 40), "inline");
    let (x, y) = cell(&app, app.cursor);
    assert_eq!(drag(&mut app, (4, 0), (x + 9, y)), None);
}
