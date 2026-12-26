//! The app on OpenTUI: events in, frames out. Nothing runs while nothing happens: a timer is set only when
//! something is due, and frames are drawn only after a change or while the page glides.

use crate::app::{App, Ask, Focus};
use crate::canvas::Buffer;
use crate::view::{Hit, Hits};
use crate::worker::{News, Source, Worker};
use crate::{colours, editor, input, resume, run, view};
use opentui::app::{AppProxy, TimerId};
use opentui::input::KeyEventKind;
use opentui::prelude::*;
use std::cell::{RefCell, RefMut};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// The newest reading of the session, on its way from the worker's thread.
struct Arrived(Arc<Mutex<Option<Reading>>>);
type Reading = Result<News, String>;
type Paste = Rc<dyn Fn(&mut Cx<'_>, &str)>;

/// Hands readings to the screen. A new one replaces the one still waiting: while an editor has the terminal,
/// they would pile up, each a whole session. It says false once the app has ended.
pub fn teller(proxy: AppProxy) -> impl Fn(Reading) -> bool + Send + 'static {
    let newest = Arc::new(Mutex::new(None));
    move |reading| {
        let waiting = newest.lock().expect("never held while something can fail").replace(reading).is_some();
        waiting || proxy.send(Arrived(newest.clone())).is_ok()
    }
}

pub struct Screen {
    pub app: App,
    worker: Option<Worker>,
    /// What was asked to be shown, and what the terminal was last told to bring back.
    pub asked: Source,
    told: Option<Source>,
    /// Why the app had to end.
    pub failed: Option<String>,
    picture: Custom<Buffer>,
    /// Cuts the comment box to the rows the page shows of it.
    desk: View,
    on_desk: Option<Textarea>,
    /// What each comment box does with pasted text.
    paste: Option<Paste>,
    hits: Hits,
    /// A frame is already on its way.
    drawing: bool,
    timer: Option<TimerId>,
}

pub type Shared = Rc<RefCell<Screen>>;

impl Screen {
    pub fn start(ui: &opentui::App, app: App, worker: Option<Worker>) -> Shared {
        let full = || Length::percent(100.0);
        let picture = Custom::new(ui, Buffer::empty((0, 0))).size(full(), full());
        let desk = View::new(ui).absolute().overflow(Overflow::Hidden).visible(false);
        ui.root().add(&picture).add(&desk);
        let screen = Rc::new(RefCell::new(Screen {
            app,
            worker,
            asked: Source::Latest,
            told: None,
            failed: None,
            picture,
            desk,
            on_desk: None,
            paste: None,
            hits: Hits::new(),
            drawing: false,
            timer: None,
        }));
        listen(ui, &screen);
        redraw(&screen, ui);
        screen
    }

    fn arrived(&mut self, news: Result<News, String>) {
        match news {
            Ok(news) if news.saves == self.app.saves => {
                self.app.sessions = news.sessions;
                self.app.refresh(news.session);
            }
            // Read before this window's last save: it would take back what is on screen.
            Ok(_) => self.worker.iter().for_each(Worker::read_again),
            Err(why) => self.failed = Some(why),
        }
        self.app.memo.forget();
    }

    /// Draws the frame about to be shown. True while the page still glides.
    fn draw(&mut self, ui: &opentui::App) -> bool {
        self.app.size = ui.size();
        self.app.tick();
        // Selected text wears this look's colours, in a comment too.
        let theme = run::theme(&self.app.theme());
        if ui.theme() != theme {
            ui.set_theme(theme);
        }
        let mut buffer = Buffer::empty(self.app.size);
        self.hits = view::draw(&self.app, &mut buffer);
        self.picture.update(|picture| *picture = buffer);
        self.place_box(ui);
        self.app.glide.is_some()
    }

    /// Puts the comment box over the rows kept for it, or takes it away.
    fn place_box(&mut self, ui: &opentui::App) {
        let wanted = self.app.writing.as_ref().filter(|_| self.app.focus == Focus::Writing).map(|w| w.area.clone());
        if self.on_desk.as_ref().map(Widget::id) != wanted.as_ref().map(Widget::id) {
            self.desk.clear().visible(wanted.is_some());
            match &wanted {
                Some(area) => {
                    self.desk.add(area);
                    // The box would take a paste itself, unseen by the page around it, and it would not be saved.
                    // Only a handler of its own comes before that.
                    if let Some(paste) = &self.paste {
                        let paste = paste.clone();
                        area.on_paste(move |cx, text| paste(cx, text));
                    }
                    area.absolute().position(Edge::Left, 0).focus();
                }
                None => ui.blur(),
            }
            self.on_desk = wanted;
        }
        let Some(area) = &self.on_desk else { return };
        let mut rows =
            self.hits.iter().filter_map(|(at, hit)| if let Hit::Box(row) = hit { Some((at, *row)) } else { None });
        let (Some((top, hidden)), Some((bottom, _))) = (rows.clone().next(), rows.next_back()) else {
            self.desk.visible(false);
            return;
        };
        let height = bottom.y + 1 - top.y;
        self.desk.visible(true).position(Edge::Left, top.x).position(Edge::Top, top.y).size(top.width, height);
        let t = self.app.theme();
        let own = |color: Color, none: Color| if color == crate::looks::OWN { none } else { color };
        let text = own(t.p.text, Color::DEFAULT_FOREGROUND);
        area.position(Edge::Top, -(hidden as i32))
            .size(top.width, self.app.box_rows() as u16)
            .colors(text, Color::TRANSPARENT)
            .focused_colors(text, Color::TRANSPARENT)
            .cursor_color(own(t.p.ink, Color::DEFAULT_FOREGROUND));
    }
}

fn listen(ui: &opentui::App, screen: &Shared) {
    let at = screen.clone();
    ui.on_key_capture(move |cx, key| {
        // Ctrl+Z goes to the shell, as in any terminal program, except where it undoes typing.
        if key.matches("ctrl+z") && at.borrow().app.focus != Focus::Writing {
            return;
        }
        cx.stop_propagation();
        if key.kind != KeyEventKind::Release {
            act(&at, cx, |screen| run::on_key(&mut screen.app, *key));
        }
    });
    let at = screen.clone();
    let paste = move |cx: &mut Cx<'_>, text: &str| {
        act(&at, cx, |screen| {
            input::paste(&mut screen.app, text);
            screen.app.memo.forget();
        });
        cx.stop_propagation();
    };
    screen.borrow_mut().paste = Some(Rc::new(paste.clone()));
    ui.on_paste(paste);
    let at = screen.clone();
    ui.on_mouse(move |cx, mouse| {
        use MouseEventKind::{Down, Drag, ScrollDown, ScrollUp, Up};
        let left = matches!(mouse.kind, Down(MouseButton::Left) | Drag(MouseButton::Left) | Up(MouseButton::Left));
        if left || matches!(mouse.kind, ScrollDown | ScrollUp) {
            act(&at, cx, |screen| {
                run::on_mouse(&mut screen.app, *mouse, &screen.hits);
            });
        }
    });
    let at = screen.clone();
    ui.on_resize(move |cx, _, _| {
        act(&at, cx, |screen| {
            screen.app.selection = None;
            screen.app.memo.forget();
        })
    });
    let at = screen.clone();
    ui.on_message(move |cx, news: &Arrived| {
        let news = news.0.lock().expect("never held while something can fail").take();
        if let Some(news) = news {
            act(&at, cx, |screen| screen.arrived(news));
        }
    });
    // The terminal turned dark or light while the app was open.
    ui.on_color_scheme(|cx| cx.refresh_palette());
    let at = screen.clone();
    ui.on_palette(move |cx, palette| {
        let own = colours::Terminal::of(palette);
        act(&at, cx, |screen| screen.app.terminal = own.or(screen.app.terminal));
    });
}

/// Does one thing to the app, then what follows from it: saving, asking, a timer and a frame.
fn act(screen: &Shared, cx: &mut Cx<'_>, work: impl FnOnce(&mut Screen)) {
    let mut now = screen.borrow_mut();
    now.app.size = cx.size();
    work(&mut now);
    follow(screen, now, cx);
}

fn follow(screen: &Shared, mut now: RefMut<'_, Screen>, cx: &mut Cx<'_>) {
    now.app.tick();
    if let Some(worker) = &now.worker {
        // A comment saved after a pause in typing is a save too: older readings must wait for it.
        worker.saves.store(now.app.saves, Ordering::SeqCst);
    }
    if now.app.quit || now.failed.is_some() {
        // Only the person ends it. A terminal that closes does not come here, and brings it back.
        cx.clear_program_resume();
        cx.quit();
        return;
    }
    match now.app.ask.take() {
        Some(Ask::Show(source)) => {
            now.app.memo.forget();
            now.app.loaded = false;
            now.app.session = Default::default();
            now.app.fresh = Default::default();
            now.app.search = None;
            now.worker.iter().for_each(|worker| worker.show(source.clone()));
            now.asked = source;
        }
        Some(Ask::Edit { path, line }) => {
            let root = now.app.project.as_ref().map(|p| p.root().to_path_buf()).unwrap_or_default();
            let at = screen.clone();
            cx.release_terminal(move |cx| {
                let why = editor::open(&root.join(path), line).err();
                act(&at, cx, |screen| screen.app.notice = why);
            });
        }
        Some(Ask::Copy(text)) => {
            let copied = cx.copy_to_clipboard(&text);
            now.app.notice = Some(match text.lines().count() {
                _ if !copied => "The clipboard did not take it.".into(),
                1 => "Copied.".into(),
                lines => format!("Copied {lines} lines."),
            });
            now.app.tick();
        }
        None => {}
    }
    if now.app.loaded {
        let shown = resume::shown(&now.asked, &now.app.session);
        if now.told.as_ref() != Some(&shown) {
            resume::report(cx, &shown);
            now.told = Some(shown);
        }
    }
    if let Some(timer) = now.timer.take() {
        cx.cancel_timer(timer);
    }
    if let Some(wait) = now.app.next_tick() {
        let at = screen.clone();
        now.timer = Some(cx.set_timeout(wait, move |cx| act(&at, cx, |screen| screen.timer = None)));
    }
    drop(now);
    redraw(screen, cx);
}

/// Asks for one frame, however many things changed before it.
fn redraw(screen: &Shared, ui: &opentui::App) {
    if !std::mem::replace(&mut screen.borrow_mut().drawing, true) {
        let at = screen.clone();
        ui.animate(move |cx, _| {
            let mut screen = at.borrow_mut();
            screen.drawing = screen.draw(cx);
            screen.drawing
        });
    }
}
