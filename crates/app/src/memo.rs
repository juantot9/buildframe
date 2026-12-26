//! The page's rows, built once while nothing changes. A big Step takes milliseconds to lay out, and
//! one key used to lay it out five times, then once more for each frame of the glide that followed.
//!
//! Rows depend on the session and on what `Page` holds. The memo keeps them with everything of the
//! `Page` but the session, so a different cursor, width or setting builds them again. The session it
//! cannot compare cheaply: so the memo is used only by the event loop in `run`, which forgets it after
//! anything that may change the session (keys, the mouse, pastes, news, another source). Everything
//! else, and every test that presses keys directly, builds rows fresh.

use crate::app::App;
use crate::doc::{Page, Row, Scope};
use buildframe_core::Place;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Key {
    scope: Scope,
    width: usize,
    margin: bool,
    split: bool,
    roomy: bool,
    wrap: bool,
    title: bool,
    writing: Option<(Place, usize)>,
}

impl Key {
    fn of(page: &Page) -> Key {
        let Page { session: _, scope, width, margin, split, roomy, wrap, title, writing } = *page;
        Key { scope, width, margin, split, roomy, wrap, title, writing }
    }
}

#[derive(Default)]
pub struct Memo {
    on: Cell<bool>,
    kept: RefCell<Option<(Key, Rc<Vec<Row>>)>>,
}

impl Memo {
    /// Only the event loop turns it on: it alone knows when the session may have changed.
    pub fn turn_on(&self) {
        self.on.set(true);
    }
    /// After anything that may have changed the session.
    pub fn forget(&self) {
        self.kept.take();
    }
}

impl App {
    /// The rows of the page as it is now: kept from the last time when nothing changed since.
    pub fn rows(&self) -> Rc<Vec<Row>> {
        let page = self.page();
        if !self.memo.on.get() {
            return Rc::new(page.rows());
        }
        let key = Key::of(&page);
        let mut kept = self.memo.kept.borrow_mut();
        match &*kept {
            Some((known, rows)) if *known == key => rows.clone(),
            _ => {
                let rows = Rc::new(page.rows());
                *kept = Some((key, rows.clone()));
                rows
            }
        }
    }
}
