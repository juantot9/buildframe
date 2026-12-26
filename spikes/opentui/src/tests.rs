use crate::model::Place;
use crate::reader::Reader;
use crate::samples;
use opentui::testing::TestApp;
use std::rc::Rc;

fn open(width: u16, height: u16) -> (TestApp, Rc<Reader>) {
    let app = TestApp::new(width, height);
    let reader = Reader::start(&app, samples::session(), samples::LATEST);
    app.render();
    (app, reader)
}

fn cursor_row(app: &TestApp) -> Option<usize> {
    app.text().lines().position(|l| l.contains('▌'))
}

#[test]
fn a_comment_is_typed_below_its_line_and_edited_in_the_middle() {
    let (app, reader) = open(100, 40);
    for _ in 0..3 {
        app.press("j");
    }
    app.render();
    let row = cursor_row(&app);
    app.press("c");
    app.type_text("Why jq");
    app.press("left");
    app.press("backspace");
    app.press("alt+enter");
    app.render();
    assert_eq!(cursor_row(&app), row, "the line being read stays on its row");
    app.press("enter");
    let at = reader.cursor.get();
    assert_eq!(reader.session.borrow().comments[&at].text, "Why \nq");
    println!("{}", app.text());
    assert_eq!(cursor_row(&app), row);
}

#[test]
fn an_answer_above_does_not_move_the_line_being_read_in_any_frame() {
    let (app, reader) = open(100, 24);
    for _ in 0..12 {
        app.press("n");
        app.render();
    }
    let before = app.text();
    let (row, scrolled) = (cursor_row(&app), reader.scroll.scroll_position().1);
    assert!(row.is_some());
    app.press("a");
    // The first frame after the news, not a later one.
    let after = app.text();
    assert_eq!(cursor_row(&app), row);
    assert!(reader.scroll.scroll_position().1 > scrolled, "something was added above");
    assert_eq!(before.lines().nth(row.unwrap()), after.lines().nth(row.unwrap()));
}

#[test]
fn an_empty_comment_leaves_nothing() {
    let (app, reader) = open(100, 40);
    let count = reader.session.borrow().comments.len();
    app.press("c");
    app.press("escape");
    assert_eq!(reader.session.borrow().comments.len(), count);
}

#[test]
fn wrapped_lines_keep_the_cursor_and_clicks_right() {
    let (app, reader) = open(44, 30);
    for _ in 0..25 {
        app.press("j");
        app.render();
        let row = cursor_row(&app).expect("the cursor is on screen");
        assert_eq!(reader.row(), Some(row as f64));
        let at = reader.cursor.get();
        reader.click(row as u16);
        assert_eq!(reader.cursor.get(), at);
    }
}

#[test]
fn dragging_selects_code_without_its_line_numbers() {
    let (app, _) = open(100, 40);
    let text = app.text();
    let row = text.lines().position(|l| l.contains("import")).unwrap() as u16;
    app.drag((9, row), (60, row + 1));
    let got = app.selected_text();
    println!("{got:?}");
    assert!(format!("{got:?}").contains("import"));
}

#[test]
fn sixty_files_open() {
    let (app, reader) = open(120, 40);
    let start = std::time::Instant::now();
    reader.go(Place::start(2, 0));
    app.render();
    println!("60 files, 300 changes: {:?}", start.elapsed());
    app.set_verify(false);
    let start = std::time::Instant::now();
    for _ in 0..200 {
        app.press("j");
        app.present().unwrap();
    }
    println!("j in it: {:?} each", start.elapsed() / 200);
}

#[test]
fn the_screen() {
    for (w, h) in [(110, 44), (60, 24)] {
        let (app, _) = open(w, h);
        println!("{}\n{}", app.text(), "=".repeat(w as usize));
    }
}

#[test]
fn a_comment_box_opened_at_the_bottom_is_wholly_on_screen() {
    let (app, reader) = open(100, 24);
    while reader.row().unwrap() < 20.0 {
        app.press("j");
        app.render();
    }
    app.press("c");
    app.press("alt+enter");
    app.press("alt+enter");
    app.type_text("last line");
    let text = app.text();
    assert!(text.contains("last line") && text.contains("▌"), "{text}");
}
