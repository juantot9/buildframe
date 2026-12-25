//! Kept rows (`memo.rs`) draw exactly what fresh rows draw, through the keys and news the loop takes.

use crate::app::App;
use crate::config::{SETTINGS, Setting};
use crate::run::on_key;
use crate::samples;
use crate::shot::{press_with, sample};
use crate::tests::text;

const KEYS: [&str; 22] = [
    " ",
    "<back><back>",
    "<tab><down><enter>",
    "/limit",
    "<esc><esc>",
    "v<down>",
    "<esc>o<down><right>",
    "<esc>,<down><right>",
    "<esc>?limit",
    "<enter>c hello<enter>",
    "x",
    "<esc>m<left><left><left>",
    "mmu",
    "<tab>jjl<enter><esc>",
    "vhkl",
    "<esc>bb",
    "]]]<down><down>",
    "d",
    "c a comment that wraps over more than one line of the page<enter>",
    "<pgdn><pgdn><pgup>",
    "Gg",
    "<esc>e",
];

/// Every frame the event loop would draw, with kept rows or with fresh ones.
fn frames(size: (u16, u16), page: &str, keep: bool) -> Vec<String> {
    let mut app = sample(size);
    // A glide depends on the clock, and the two windows must draw alike.
    while !app.config.is(Setting::Motion, "instant") {
        app.config.turn(Setting::Motion, 1);
    }
    while !app.config.is(Setting::Page, page) {
        app.config.turn(Setting::Page, 1);
    }
    if keep {
        app.memo.turn_on();
    }
    let mut drawn = vec![text(&app)];
    let news = |app: &mut App, session| {
        app.refresh(session);
        app.memo.forget();
    };
    for (at, keys) in KEYS.iter().enumerate() {
        press_with(&mut app, keys, |app, key| {
            on_key(app, key);
            drawn.push(text(app));
            // A frame drawn again with nothing new, as a glide or a notice does.
            drawn.push(text(app));
        });
        if at == 8 {
            news(&mut app, samples::working(0));
        } else if at == 15 {
            news(&mut app, samples::working(2));
        }
        drawn.push(text(&app));
    }
    drawn
}

#[test]
fn kept_rows_draw_what_fresh_rows_draw() {
    let pages = SETTINGS.iter().find(|row| row.setting == Setting::Page).unwrap().options;
    for size in [(60, 30), (130, 40), (190, 50)] {
        for page in pages {
            let (fresh, kept) = (frames(size, page, false), frames(size, page, true));
            assert_eq!(fresh.len(), kept.len());
            for (at, (a, b)) in fresh.iter().zip(&kept).enumerate() {
                assert_eq!(a, b, "frame {at}, {page} at {size:?}");
            }
        }
    }
}
