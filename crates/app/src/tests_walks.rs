//! The long walks through the sample: every option drawn at every width, and Space read through every
//! change. Each case is its own test, so they run side by side instead of one after another.

use crate::app::{App, Focus};
use crate::config::Setting;
use crate::samples;
use crate::shot::{press, sample};
use crate::tests::{ALL_SIZES, each_option_at, set, text};
use buildframe_core::{Place, Session};

fn draws_at(size: (u16, u16)) {
    each_option_at(size, |app, _| {
        for state in [samples::session(), samples::working(0), samples::working(2), Session::default()] {
            app.open(state);
            for keys in [
                " ",
                "<tab><down><enter>",
                "/limit",
                "<esc><esc>",
                "v<down>",
                "<esc>o<down><right>",
                "<esc>,<down>",
                "<esc>?limit",
                "<enter>c hello",
                "<esc>m<left><left><left>",
                "<tab>jjl<enter><esc>",
                "vhkl",
                "<esc>bb",
                ",",
                "<esc>e",
            ] {
                press(app, keys);
                text(app);
            }
            app.focus = Focus::Reader;
            app.leave_panel();
        }
    });
}

#[test]
fn every_option_and_window_draws_at_60_columns() {
    draws_at(ALL_SIZES[0]);
}
#[test]
fn every_option_and_window_draws_at_100_columns() {
    draws_at(ALL_SIZES[1]);
}
#[test]
fn every_option_and_window_draws_at_130_columns() {
    draws_at(ALL_SIZES[2]);
}
#[test]
fn every_option_and_window_draws_at_190_columns() {
    draws_at(ALL_SIZES[3]);
}
#[test]
fn every_option_and_window_draws_in_a_tiny_window() {
    draws_at(ALL_SIZES[4]);
}
#[test]
fn every_option_and_window_draws_in_a_small_window() {
    draws_at(ALL_SIZES[5]);
}

/// Presses `key` until `end` is said, and lists the changes it stopped in.
fn walk(app: &mut App, key: &str, end: &str) -> Vec<Place> {
    let mut seen = vec![Place { line: 0, ..app.cursor }];
    while app.notice.as_deref() != Some(end) {
        press(app, key);
        let here = Place { line: 0, ..app.cursor };
        if *seen.last().unwrap() != here {
            seen.push(here);
        }
        assert!(seen.len() < 1000);
    }
    seen
}

fn space_reaches_every_change(setting: Setting, option: &str, size: (u16, u16)) {
    let mut app = sample(size);
    set(&mut app, setting, option);
    app.cursor = Place::default();
    app.show_start();
    let seen = walk(&mut app, " ", "That was the last change.");
    let all: usize = app.session.steps.iter().flat_map(|s| &s.files).map(|f| f.changes.len().max(1)).sum();
    assert_eq!(seen.len(), all, "{option} at {size:?}");
}

const NARROW: (u16, u16) = (60, 30);
const WIDE: (u16, u16) = (130, 40);

#[test]
fn space_reaches_every_change_once_and_in_order_on_a_whole_step_narrow() {
    space_reaches_every_change(Setting::Page, "whole Step", NARROW);
}
#[test]
fn space_reaches_every_change_once_and_in_order_on_a_whole_step_wide() {
    space_reaches_every_change(Setting::Page, "whole Step", WIDE);
}
#[test]
fn space_reaches_every_change_once_and_in_order_one_file_at_a_time_narrow() {
    space_reaches_every_change(Setting::Page, "one file at a time", NARROW);
}
#[test]
fn space_reaches_every_change_once_and_in_order_one_file_at_a_time_wide() {
    space_reaches_every_change(Setting::Page, "one file at a time", WIDE);
}
#[test]
fn space_reaches_every_change_once_and_in_order_side_by_side_narrow() {
    space_reaches_every_change(Setting::Diff, "side by side", NARROW);
}
#[test]
fn space_reaches_every_change_once_and_in_order_side_by_side_wide() {
    space_reaches_every_change(Setting::Diff, "side by side", WIDE);
}
#[test]
fn space_reaches_every_change_once_and_in_order_with_comments_below_narrow() {
    space_reaches_every_change(Setting::Comments, "below the line", NARROW);
}
#[test]
fn space_reaches_every_change_once_and_in_order_with_comments_below_wide() {
    space_reaches_every_change(Setting::Comments, "below the line", WIDE);
}

fn reading_back_returns(size: (u16, u16), option: &str) {
    let mut app = sample(size);
    set(&mut app, Setting::Diff, option);
    app.cursor = Place::start(5, 0);
    app.show_start();
    let mut there = walk(&mut app, " ", "That was the last change.");
    let back = walk(&mut app, "<back>", "This is the first change.");
    there.reverse();
    assert_eq!(there[..], back[..there.len()], "{option} at {size:?}");
}

#[test]
fn reading_back_returns_through_the_same_changes_when_narrow() {
    reading_back_returns((60, 30), "inline");
}
#[test]
fn reading_back_returns_through_the_same_changes_when_short() {
    reading_back_returns((130, 24), "inline");
}
#[test]
fn reading_back_returns_through_the_same_changes_side_by_side() {
    reading_back_returns((190, 40), "side by side");
}
