//! The app on OpenTUI itself: its events, its timers and its frames, with no terminal behind it.

use crate::app::{App, Focus};
use crate::samples;
use crate::screen::{Screen, Shared};
use opentui::input::{KeyCode, KeyEvent, Modifiers};
use opentui::testing::TestApp;
use std::time::Duration;

fn started(size: (u16, u16)) -> (TestApp, Shared) {
    let ui = TestApp::with_options(size.0, size.1, crate::run::options());
    let mut app = App::new(size);
    app.ui = Some(ui.app().clone());
    app.memo.turn_on();
    app.open(samples::session());
    let screen = Screen::start(&ui, app, None);
    ui.render();
    (ui, screen)
}

fn seen(ui: &TestApp) -> String {
    ui.render().text()
}

fn row_with(screen: &str, words: &str) -> usize {
    screen.lines().position(|l| l.contains(words)).unwrap_or_else(|| panic!("no {words:?} in\n{screen}"))
}

#[test]
fn opentui_shows_what_the_screens_draw() {
    for size in [(60, 30), (130, 40), (190, 50)] {
        let (ui, screen) = started(size);
        for keys in ["", "]", "v", "?", "o"] {
            keys.chars().for_each(|key| ui.type_text(&key.to_string()));
            ui.advance(Duration::from_millis(120));
            let shown = seen(&ui);
            let drawn = crate::tests::text(&screen.borrow().app);
            for (shown, drawn) in shown.lines().zip(drawn.lines()) {
                assert_eq!(shown.trim_end(), drawn.trim_end(), "after {keys:?} at {size:?}");
            }
            ui.press("escape");
        }
    }
}

#[test]
fn a_comment_is_edited_anywhere_in_its_text() {
    // Below the line, and beside it.
    for size in [(100, 40), (190, 50)] {
        let (ui, screen) = started(size);
        ui.type_text("]jj");
        ui.advance(Duration::from_millis(120));
        let line = { screen.borrow().app.session.line(screen.borrow().app.cursor).unwrap().text.trim().to_string() };
        let before = row_with(&seen(&ui), &line);
        ui.type_text("cWhy ths?");
        for _ in 0..2 {
            ui.press("left");
        }
        ui.type_text("i");
        let screen_now = seen(&ui);
        assert!(screen_now.contains("Why this?"), "{screen_now}");
        assert_eq!(row_with(&screen_now, &line), before, "the line being commented on moved");
        ui.press("end");
        ui.key(KeyEvent::new(KeyCode::Enter, Modifiers::ALT));
        ui.paste("Pasted\r\nlines");
        let screen_now = seen(&ui);
        assert_eq!(row_with(&screen_now, "lines"), row_with(&screen_now, "Why this?") + 2, "{screen_now}");
        ui.press("ctrl+z");
        ui.press("ctrl+w");
        ui.press("ctrl+z");
        ui.press("enter");
        let screen = screen.borrow();
        assert_eq!((screen.app.focus, screen.app.writing.is_none()), (Focus::Reader, true));
        assert_eq!(screen.app.session.comments[&screen.app.cursor].text.trim_end(), "Why this?");
        drop(screen);
        assert!(seen(&ui).contains("Why this?"));
        assert!(ui.focused().is_none());
    }
}

#[test]
fn a_pasted_comment_is_seen_whole_and_kept() {
    let (ui, screen) = started((100, 40));
    ui.type_text("]jj");
    ui.advance(Duration::from_millis(120));
    ui.type_text("c");
    seen(&ui);
    ui.paste("One\r\ntwo\nthree");
    let screen_now = seen(&ui);
    assert_eq!(row_with(&screen_now, "three"), row_with(&screen_now, "One") + 2, "{screen_now}");
    ui.press("enter");
    let screen = screen.borrow();
    assert_eq!(screen.app.session.comments[&screen.app.cursor].text, "One\ntwo\nthree");
}

#[test]
fn a_long_comment_scrolls_in_its_box_and_its_line_stays() {
    let (ui, screen) = started((100, 24));
    ui.type_text("]jj");
    ui.advance(Duration::from_millis(120));
    ui.type_text("c");
    for n in 0..40 {
        ui.type_text(&format!("line {n}"));
        ui.key(KeyEvent::new(KeyCode::Enter, Modifiers::ALT));
    }
    ui.type_text("the end");
    let line = { screen.borrow().app.session.line(screen.borrow().app.cursor).unwrap().text.trim().to_string() };
    let shown = seen(&ui);
    assert!(row_with(&shown, &line) < row_with(&shown, "the end"), "{shown}");
    assert!(row_with(&shown, "Enter done") > row_with(&shown, "the end"));
}

#[test]
fn an_idle_app_does_nothing_and_a_notice_leaves_by_itself() {
    let (ui, _screen) = started((100, 40));
    assert_eq!(ui.idle(Duration::from_secs(10)).frames, 0);
    ui.type_text("x");
    assert!(seen(&ui).contains("There is no unsent comment"));
    ui.advance(Duration::from_secs(6));
    assert!(!seen(&ui).contains("There is no unsent comment"));
    assert_eq!(ui.idle(Duration::from_secs(10)).wakeups, 0);
}

#[test]
fn quitting_and_the_mouse_reach_the_app() {
    let (ui, screen) = started((130, 40));
    let before = screen.borrow().app.screen_row;
    ui.scroll(80, 20, true);
    assert_ne!(screen.borrow().app.screen_row, before);
    // Shift+Space, as terminals with the Kitty keyboard send it, goes back to where Space came from.
    ui.type_text("]");
    let start = screen.borrow().app.cursor;
    ui.type_text(" ");
    assert_ne!(screen.borrow().app.cursor, start);
    ui.feed(b"\x1b[32;2u");
    assert_eq!(screen.borrow().app.cursor, start);
    ui.resize(60, 30);
    ui.render();
    assert_eq!(screen.borrow().app.size, (60, 30));
    ui.type_text("q");
    assert!(ui.is_quitting());
}

#[test]
fn the_colours_follow_a_terminal_that_turns_light() {
    use opentui::input::{Event, OscColor};
    let (ui, screen) = started((100, 40));
    assert!(screen.borrow().app.terminal.is_none());
    ui.event(Event::ColorScheme);
    let grey = opentui::style::Color::hex(0x808080);
    (0..7).for_each(|slot| ui.event(Event::Color(OscColor::Palette(slot, grey))));
    ui.event(Event::Color(OscColor::Foreground(opentui::style::Color::hex(0x000000))));
    ui.event(Event::Color(OscColor::Background(opentui::style::Color::hex(0xFFFFFF))));
    ui.event(Event::Color(OscColor::Cursor(grey)));
    assert_eq!(screen.borrow().app.terminal.unwrap().ground, (255, 255, 255));
}

#[test]
fn only_the_newest_reading_waits_for_the_screen() {
    let (ui, screen) = started((100, 40));
    let tell = crate::screen::teller(ui.app().proxy());
    // More than OpenTUI queues, as when an editor has the terminal for an hour.
    for n in 0..5000 {
        let session = buildframe_core::Session { id: format!("{n}"), ..Default::default() };
        assert!(tell(Ok(crate::worker::News { session, sessions: vec![], saves: 0 })), "reading {n}");
    }
    ui.render();
    assert_eq!(screen.borrow().app.session.id, "4999");
    assert!(tell(Err("Git is gone.".into())));
    ui.render();
    assert_eq!(screen.borrow().failed.as_deref(), Some("Git is gone."));
}

#[test]
fn selected_text_wears_the_colours_of_the_look() {
    use crate::config::Setting;
    let (ui, screen) = started((100, 40));
    screen.borrow_mut().app.config.turn(Setting::Theme, 1);
    screen.borrow_mut().app.config.turn(Setting::Ground, 1);
    ui.type_text("]jjcselected");
    ui.advance(Duration::from_millis(120));
    ui.press("ctrl+shift+left");
    let p = screen.borrow().app.theme().p;
    let frame = ui.render();
    let y = row_with(&frame.text(), "selected");
    let marked =
        (0..100).filter(|x| frame.cell(*x, y as u32).is_some_and(|c| c.bg == p.mark && c.fg == p.on_mark)).count();
    assert_eq!(marked, "selected".len());
}

#[test]
fn dragging_past_the_edge_scrolls_until_the_button_goes_up() {
    use opentui::input::{MouseButton::Left, MouseEventKind::*};
    let (ui, screen) = started((100, 24));
    ui.type_text("]");
    ui.advance(Duration::from_secs(1));
    ui.render();
    let top = || {
        let app = &screen.borrow().app;
        app.top(&app.rows())
    };
    let before = top();
    ui.mouse(Down(Left), 60, 12);
    ui.mouse(Drag(Left), 70, 23);
    (0..50).for_each(|_| ui.advance(Duration::from_millis(10)));
    let scrolled = top() - before;
    assert!((10..=14).contains(&scrolled), "{scrolled} rows in half a second");
    ui.mouse(Up(Left), 70, 23);
    ui.render();
    let stopped = top();
    ui.advance(Duration::from_secs(10));
    assert_eq!(top(), stopped);
    assert_eq!(ui.idle(Duration::from_secs(10)).wakeups, 0);
    // Tests have no clipboard, so the app says that it was not copied.
    ui.mouse(Down(Left), 60, 12);
    ui.mouse(Up(Left), 70, 13);
    assert!(seen(&ui).contains("The clipboard did not take it."));
}
