//! The page of code. Comments are widgets between pieces of a change, so layout makes room for them.

use crate::look::Look;
use crate::model::{Comment, CommentState, Place, Session};
use crate::piece::Piece;
use opentui::prelude::*;
use opentui::widget::ScrollAction;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const HINTS: &str = "j k line   n p change   Space b page   h l Step   c comment   a an answer arrives   q quit";
const WRITING: &str = "Enter done   Alt+Enter new line   Ctrl+Z undo   Esc done";

pub struct Reader {
    app: App,
    look: Cell<Look>,
    title: Text,
    place: Text,
    hints: Text,
    pub scroll: ScrollBox,
    pub session: RefCell<Session>,
    pub cursor: Cell<Place>,
    changes: RefCell<Vec<(Place, View)>>,
    pieces: RefCell<Vec<Piece>>,
    writing: RefCell<Option<Textarea>>,
    /// The page's height, and whether what changes it now is above the line being read.
    height: Cell<f32>,
    above: Cell<bool>,
}

impl Reader {
    pub fn start(app: &App, session: Session, step: usize) -> Rc<Reader> {
        let look = Look::of(app.theme_mode().unwrap_or(ThemeMode::Dark));
        let reader = Rc::new(Reader {
            app: app.clone(),
            look: Cell::new(look),
            title: Text::new(app, "").bold().truncate(true).wrap(WrapMode::None),
            place: Text::new(app, "").truncate(true).wrap(WrapMode::None),
            hints: Text::new(app, HINTS).truncate(true).wrap(WrapMode::None),
            // j, k and Space belong to the cursor, not to the scroll box.
            scroll: ScrollBox::new(app).grow(1.0).set_keymap(Keymap::<ScrollAction>::new()),
            session: RefCell::new(session),
            cursor: Cell::new(Place::start(step, 0)),
            changes: RefCell::default(),
            pieces: RefCell::default(),
            writing: RefCell::new(None),
            height: Cell::new(0.0),
            above: Cell::new(false),
        });
        app.root().add(&reader.title).add(&reader.place).add(&reader.scroll).add(&reader.hints);
        reader.show_step();
        app.on_key({
            let reader = Rc::clone(&reader);
            move |cx, key| reader.key(cx, key)
        });
        // Runs once the new layout is known and before it is drawn. `Widget::rect` is still the last frame's here.
        reader.scroll.content_view().on_resize({
            let reader = Rc::clone(&reader);
            move |_, rect| {
                let grew = rect.height - reader.height.replace(rect.height);
                if reader.above.take() {
                    reader.scroll.scroll_by(0.0, f64::from(grew));
                }
            }
        });
        app.on_theme_mode({
            let reader = Rc::clone(&reader);
            move |cx, mode| {
                cx.set_theme(Look::theme(mode));
                reader.finish();
                reader.look.set(Look::of(mode));
                reader.show_step();
            }
        });
        reader
    }

    /// Builds the whole page of the cursor's Step.
    fn show_step(&self) {
        let (look, at) = (self.look.get(), self.cursor.get());
        self.title.fg(look.text);
        self.hints.fg(look.quiet);
        self.scroll.clear();
        self.changes.borrow_mut().clear();
        self.pieces.borrow_mut().clear();
        let session = self.session.borrow();
        let step = &session.steps[at.step];
        for (file, f) in step.files.iter().enumerate() {
            let about = f.author.words().map(|w| format!("   {w}")).unwrap_or_default();
            let head = Text::new(
                &self.app,
                vec![
                    Span::styled(format!("  {}", f.path), Style::new().fg(look.text).bold()),
                    Span::styled(format!("{about}   {}", f.size_words()), Style::new().fg(look.quiet)),
                ],
            );
            self.scroll.add(&head.bg(look.panel).margin_edge(Edge::Top, if file == 0 { 0 } else { 1 }));
            for (change, c) in f.changes.iter().enumerate() {
                self.scroll.add(&Text::new(&self.app, format!("         {}", c.label)).fg(look.quiet).bold());
                let view = View::new(&self.app).column();
                self.scroll.add(&view);
                self.changes.borrow_mut().push((Place { step: at.step, file, change, line: 0 }, view));
            }
        }
        drop(session);
        for (first, view) in self.changes.borrow().iter() {
            self.fill(*first, view);
        }
        self.scroll.scroll_to(0.0, 0.0);
        self.mark(true);
    }

    /// Splits a change at its comments.
    fn fill(&self, first: Place, view: &View) {
        view.clear();
        self.pieces.borrow_mut().retain(|p| !p.first.same_change(&first));
        let (look, session) = (self.look.get(), self.session.borrow());
        let lines = &session.steps[first.step].files[first.file].changes[first.change].lines;
        let mut from = 0;
        for line in 0..lines.len() {
            let note = session.comments.get(&Place { line, ..first });
            if note.is_none() && line + 1 < lines.len() {
                continue;
            }
            match Piece::new(&self.app, &look, Place { line: from, ..first }, &lines[from..=line]) {
                Ok(piece) => {
                    view.add(&piece.numbers);
                    self.pieces.borrow_mut().push(piece);
                }
                Err(why) => return self.app.fail(why),
            }
            from = line + 1;
            if let Some(note) = note {
                view.add(&self.note(&look, note));
            }
        }
    }

    fn frame(&self, look: &Look) -> View {
        let edge = View::new(&self.app).column().border(BorderStyle::Heavy).border_sides(Sides::LEFT);
        edge.border_color(look.note).bg(look.panel).padding_x(1).margin_edge(Edge::Left, 9)
    }

    fn note(&self, look: &Look, note: &Comment) -> View {
        let state = format!("{} {}", note.state.glyph(), note.state.words());
        let frame = self.frame(look).child(&Text::new(&self.app, state).fg(look.note).bold());
        frame.add(&Text::new(&self.app, note.text.clone()).fg(look.text));
        if let Some(answer) = &note.answer {
            frame.add(&Text::new(&self.app, answer.clone()).fg(look.text).margin_edge(Edge::Top, 1));
        }
        frame
    }

    fn refill(&self, place: Place) {
        let view = self.changes.borrow().iter().find(|(first, _)| first.same_change(&place)).map(|(_, v)| v.clone());
        if let Some(view) = view {
            self.fill(place, &view);
            self.mark(true);
        }
    }

    /// Shows or hides the cursor on its line, and says where it is.
    fn mark(&self, here: bool) {
        let (at, look) = (self.cursor.get(), self.look.get());
        if let Some(piece) = self.pieces.borrow().iter().find(|p| p.holds(&at)) {
            piece.paint(&look, at.line - piece.first.line, here);
        }
        let session = self.session.borrow();
        let step = &session.steps[at.step];
        self.title.set_text(format!("  {}   Step {} of {}", step.title, at.step + 1, session.steps.len()));
        let Some(file) = step.files.get(at.file) else {
            self.place.set_text("  No code changed in this Step.").fg(look.quiet);
            return;
        };
        let of = file.changes.len();
        self.place.set_text(format!("  {}   change {} of {of}", file.path, at.change + 1)).fg(look.quiet);
    }

    /// The screen row of the cursor's line in the latest frame.
    pub fn row(&self) -> Option<f64> {
        let at = self.cursor.get();
        self.pieces.borrow().iter().find(|p| p.holds(&at)).map(|p| p.row_of(at.line))
    }

    pub fn go(&self, to: Place) {
        self.mark(false);
        let step = self.cursor.replace(to).step;
        if step != to.step {
            return self.show_step();
        }
        self.mark(true);
        // Scrolls only as far as it must, with two lines of context.
        let (Some(row), view) = (self.row(), self.scroll.rect()) else { return };
        let (top, bottom) = (view.screen_y + 2.0, view.screen_y + f64::from(view.height) - 3.0);
        self.scroll.scroll_by(
            0.0,
            if row < top {
                row - top
            } else if row > bottom {
                row - bottom
            } else {
                0.0
            },
        );
    }

    fn line(&self, forward: bool) {
        let at = self.cursor.get();
        let last = |p: Place| {
            let session = self.session.borrow();
            let file = session.steps[p.step].files.get(p.file);
            file.and_then(|f| f.changes.get(p.change)).map_or(0, |c| c.lines.len().saturating_sub(1))
        };
        let next = || self.session.borrow().neighbour(at, forward, false).filter(|p| p.step == at.step);
        let to = match forward {
            true if at.line < last(at) => Some(Place { line: at.line + 1, ..at }),
            false if at.line > 0 => Some(Place { line: at.line - 1, ..at }),
            true => next(),
            false => next().map(|p| Place { line: last(p), ..p }),
        };
        if let Some(to) = to {
            self.go(to);
        }
    }

    pub fn write(&self) {
        let (at, look) = (self.cursor.get(), self.look.get());
        let found = self.changes.borrow().iter().find(|(first, _)| first.same_change(&at)).map(|(_, v)| v.clone());
        let Some(view) = found else { return };
        if self.session.borrow().comments.get(&at).is_some_and(|c| c.state != CommentState::NotSent) {
            return;
        }
        let empty = Comment { text: String::new(), state: CommentState::NotSent, answer: None, original: None };
        let text = self.session.borrow_mut().comments.entry(at).or_insert(empty).text.clone();
        self.refill(at);
        // The note right after the cursor's piece becomes the editor.
        let editor = Textarea::new(&self.app).colors(look.text, look.panel).focused_colors(look.text, look.panel);
        editor.unbind("enter").bind("alt+enter", EditorAction::Newline).bind("shift+enter", EditorAction::Newline);
        editor.bind("ctrl+z", EditorAction::Undo).placeholder("What should change here?").set_text(text);
        let frame = self.frame(&look);
        frame.add(&Text::new(&self.app, "○ not sent").fg(look.note).bold()).add(&editor);
        let after = {
            let pieces = self.pieces.borrow();
            let piece = pieces.iter().find(|p| p.holds(&at)).map(|p| p.numbers.as_any());
            piece.and_then(|p| view.children().iter().position(|c| c.is(&p))).unwrap_or(0) + 1
        };
        if let Some(old) = view.children().get(after) {
            old.detach();
        }
        // The box is kept on screen as it opens and grows.
        frame.on_resize({
            let scroll = self.scroll.clone();
            move |_, rect| {
                let view = scroll.rect();
                let over = rect.screen_y + f64::from(rect.height) - view.screen_y - f64::from(view.height);
                if over > 0.0 {
                    scroll.scroll_by(0.0, over);
                }
            }
        });
        view.insert(after, &frame);
        editor.focus();
        self.hints.set_text(WRITING);
        *self.writing.borrow_mut() = Some(editor);
    }

    /// Leaves the comment. An empty one goes away.
    pub fn finish(&self) {
        let Some(editor) = self.writing.borrow_mut().take() else { return };
        let (at, text) = (self.cursor.get(), editor.text());
        if text.trim().is_empty() {
            self.session.borrow_mut().comments.remove(&at);
        } else if let Some(comment) = self.session.borrow_mut().comments.get_mut(&at) {
            comment.text = text;
        }
        self.app.blur();
        self.hints.set_text(HINTS);
        self.refill(at);
    }

    /// Stands in for the agent: the first unanswered comment of this Step gets a long answer.
    pub fn answer(&self) {
        let step = self.cursor.get().step;
        let mut session = self.session.borrow_mut();
        let mut waiting: Vec<_> =
            session.comments.iter_mut().filter(|(p, c)| p.step == step && c.answer.is_none()).collect();
        waiting.sort_by_key(|(place, _)| **place);
        let Some((place, comment)) = waiting.into_iter().next() else { return };
        let place = *place;
        comment.state = CommentState::Done;
        comment.answer =
            Some("Fixed. Old callers now leave the map.\nIt is checked once a minute.\nA test covers it.".into());
        drop(session);
        self.above.set(place < self.cursor.get());
        self.refill(place);
    }

    pub fn click(&self, row: u16) {
        let view = self.scroll.rect();
        let row = f64::from(row);
        if self.writing.borrow().is_some() || row < view.screen_y || row >= view.screen_y + f64::from(view.height) {
            return;
        }
        let found = self.pieces.borrow().iter().find_map(|p| p.line_at(row).map(|line| Place { line, ..p.first }));
        if let Some(place) = found {
            self.go(place);
        }
    }

    fn key(&self, cx: &mut Cx<'_>, key: &KeyEvent) {
        if self.writing.borrow().is_some() {
            if key.matches("enter") || key.matches("escape") {
                self.finish();
            }
            return;
        }
        let at = self.cursor.get();
        let page = f64::from(self.scroll.rect().height) - 3.0;
        let is = |names: &[&str]| names.iter().any(|n| key.matches(*n));
        if is(&["q"]) {
            cx.quit();
        } else if is(&["j", "down"]) {
            self.line(true);
        } else if is(&["k", "up"]) {
            self.line(false);
        } else if is(&["n", "p"]) {
            let to = self.session.borrow().neighbour(at, key.matches("n"), false);
            to.into_iter().for_each(|to| self.go(to));
        } else if is(&["space", "pagedown"]) {
            self.scroll.scroll_by(0.0, page);
        } else if is(&["b", "pageup"]) {
            self.scroll.scroll_by(0.0, -page);
        } else if is(&["h", "left"]) && at.step > 0 {
            self.go(Place::start(at.step - 1, 0));
        } else if is(&["l", "right"]) && at.step + 1 < self.session.borrow().steps.len() {
            self.go(Place::start(at.step + 1, 0));
        } else if is(&["c", "enter"]) {
            self.write();
        } else if is(&["a"]) {
            self.answer();
        }
    }
}
