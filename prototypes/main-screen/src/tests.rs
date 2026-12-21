//! The rules the prototype must hold, checked across every layout, look and width.

use crate::app::{App, LAYOUTS, Layout};
use crate::doc::Row;
use crate::model::Place;
use crate::shot::{frame, press};

const SIZES: [(u16, u16); 4] = [(60, 30), (100, 40), (130, 40), (180, 50)];

fn text(app: &App) -> String {
    let buffer = frame(app);
    let line = |y| (0..buffer.area.width).map(|x| buffer[(x, y)].symbol().to_string()).collect::<String>();
    (0..buffer.area.height).map(line).collect::<Vec<_>>().join("\n")
}

fn screen_row(app: &App) -> i32 {
    let rows: Vec<Row> = app.page().rows();
    App::row_of(&rows, app.cursor) as i32 - app.top(&rows)
}

#[test]
fn every_layout_look_and_state_draws_at_every_width() {
    for size in SIZES.into_iter().chain([(20, 8), (40, 12)]) {
        for layout in "12345".chars() {
            for look in "6789".chars() {
                for state in ["", "=", "==", "==="] {
                    let mut app = App::new(size);
                    press(&mut app, &format!("{state}{layout}{look}"));
                    text(&app);
                    press(&mut app, " <tab><down><enter>?limit<enter>c hello<esc>m<left><left><left>");
                    text(&app);
                    press(&mut app, "-0<esc><tab><down><down>");
                    text(&app);
                }
            }
        }
    }
}

#[test]
fn space_reaches_every_change_once_and_in_order() {
    for size in SIZES {
        for layout in "1235".chars() {
            let mut app = App::new(size);
            press(&mut app, &layout.to_string());
            app.map = false;
            app.cursor = Place::default();
            app.show_start();
            let mut seen = vec![Place { line: 0, ..app.cursor }];
            for _ in 0..5000 {
                press(&mut app, " ");
                if app.notice.as_deref() == Some("That was the last change.") {
                    break;
                }
                let here = Place { line: 0, ..app.cursor };
                if *seen.last().unwrap() != here {
                    seen.push(here);
                }
            }
            let all: usize = app.session.steps.iter().flat_map(|s| &s.files).map(|f| f.changes.len().max(1)).sum();
            assert_eq!(seen.len(), all, "layout {layout} at {size:?}");
        }
    }
}

#[test]
fn live_changes_never_move_the_line_being_read() {
    for layout in LAYOUTS {
        let mut app = App::new((100, 30));
        press(&mut app, "=");
        app.layout = layout;
        app.map = false;
        press(&mut app, "<down><down><down><down>");
        let (cursor, before) = (app.cursor, text(&app).lines().skip(4).take(20).map(String::from).collect::<Vec<_>>());
        press(&mut app, "<arrive><arrive>");
        assert_eq!(app.cursor, cursor);
        assert_eq!(text(&app).lines().skip(4).take(20).collect::<Vec<_>>(), before, "{layout:?}");
        assert_eq!(app.unseen, 2);
    }
}

#[test]
fn commenting_and_answers_keep_the_line_on_its_row() {
    let mut app = App::new((100, 40));
    press(&mut app, "2<down><down><down>");
    let row = screen_row(&app);
    press(&mut app, "cWhy?");
    assert_eq!(screen_row(&app), row);
    press(&mut app, "<enter>s");
    assert_eq!(screen_row(&app), row);
    assert_eq!(app.session.comments[&app.cursor].text, "Why?");
}

#[test]
fn changing_layout_keeps_the_line() {
    for size in SIZES {
        let mut app = App::new(size);
        press(&mut app, "2]<down><down><down><down><down>");
        let place = app.cursor;
        for layout in "13452".chars() {
            press(&mut app, &layout.to_string());
            assert_eq!(app.cursor, place, "layout {layout}");
            assert!((0..size.1 as i32).contains(&screen_row(&app)));
        }
    }
}

#[test]
fn what_is_left_hides_reviewed_files_and_ends() {
    let mut app = App::new((100, 40));
    press(&mut app, "4mmmmmmmmm");
    assert_eq!(app.layout, Layout::Left);
    assert_eq!(app.session.left_in(app.cursor.step), 0);
    assert!(text(&app).contains("Nothing left to review"));
}

#[test]
fn a_huge_step_draws_quickly() {
    let mut app = App::new((180, 50));
    app.cursor = Place::start(2, 30);
    app.layout = Layout::Page;
    let start = std::time::Instant::now();
    for _ in 0..20 {
        press(&mut app, "<down>");
        frame(&app);
    }
    let each = start.elapsed() / 20;
    println!("huge Step, one long page: {each:?} per key and frame, {} rows", app.page().rows().len());
    assert!(each.as_millis() < 100);
}

fn luminance(colour: ratatui::style::Color) -> f64 {
    let ratatui::style::Color::Rgb(r, g, b) = colour else { panic!("not a fixed colour") };
    let part = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b)
}

#[test]
fn text_is_readable_on_every_fill() {
    use crate::looks::{LOOKS, Look, Theme};
    let mut poor = Vec::new();
    for look in LOOKS.into_iter().filter(|l| *l != Look::Terminal) {
        for dark in [false, true] {
            let p = Theme::new(look, dark, true).p;
            let code = [("text", p.text), ("quiet", p.quiet), ("keyword", p.keyword), ("string", p.string), ("number", p.number), ("call", p.call)];
            let fills = [("ground", p.ground), ("panel", p.panel), ("here", p.here), ("added", p.added), ("removed", p.removed)];
            let mut pairs: Vec<_> = code.iter().flat_map(|a| fills.iter().map(move |b| (*a, *b))).collect();
            pairs.extend([(("text", p.text), ("added word", p.added_word)), (("text", p.text), ("removed word", p.removed_word)), (("on mark", p.on_mark), ("mark", p.mark)), (("note", p.note), ("panel", p.panel)), (("plus", p.plus), ("added", p.added)), (("minus", p.minus), ("removed", p.removed)), (("ink", p.ink), ("ground", p.ground))]);
            for ((a, front), (b, back)) in pairs {
                let (x, y) = (luminance(front), luminance(back));
                let ratio = (x.max(y) + 0.05) / (x.min(y) + 0.05);
                if ratio < 4.5 {
                    poor.push(format!("{look:?} {} {a} on {b}: {ratio:.1}", if dark { "dark" } else { "light" }));
                }
            }
        }
    }
    assert!(poor.is_empty(), "\n{}", poor.join("\n"));
}
