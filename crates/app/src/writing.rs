//! The box a comment is written in: OpenTUI's text editor, with its cursor, selection and undo. It takes keys
//! here, on screen or not; `screen.rs` puts it over the rows the page keeps free for it.

use crate::app::App;
use crate::doc::note_width;
use opentui::input::{KeyEvent, Keymap, strip_ansi_sequences};
use opentui::widget::{EditorAction, Textarea};

pub struct Writing {
    pub area: Textarea,
    keys: Keymap<EditorAction>,
}

impl Writing {
    pub fn start(app: &App, text: &str) -> Writing {
        // Enter and Esc finish the comment (`input.rs`), so they never reach these.
        let keys = Textarea::default_keymap()
            .bind("alt+enter", EditorAction::Newline)
            .bind("shift+enter", EditorAction::Newline)
            .bind("home", EditorAction::VisualLineHome)
            .bind("end", EditorAction::VisualLineEnd)
            .bind("shift+home", EditorAction::SelectVisualLineHome)
            .bind("shift+end", EditorAction::SelectVisualLineEnd)
            .bind("ctrl+home", EditorAction::BufferHome)
            .bind("ctrl+end", EditorAction::BufferEnd)
            .bind("ctrl+shift+left", EditorAction::SelectWordBackward)
            .bind("ctrl+shift+right", EditorAction::SelectWordForward)
            .bind("ctrl+z", EditorAction::Undo)
            .bind("ctrl+y", EditorAction::Redo)
            .bind("ctrl+shift+z", EditorAction::Redo);
        Writing { area: Textarea::new(&app.ui()).set_text(text), keys }
    }

    /// Takes a key. False when it means nothing here.
    pub fn key(&self, key: &KeyEvent) -> bool {
        if let Some(action) = self.keys.get(key) {
            self.area.perform(action);
        } else if let Some(letter) = key.text() {
            self.area.insert(letter.to_string());
        } else {
            return false;
        }
        true
    }

    pub fn paste(&self, text: &str) {
        let text = strip_ansi_sequences(text).replace("\r\n", "\n").replace('\r', "\n");
        self.area.insert(text.replace(|c: char| c.is_control() && c != '\n' && c != '\t', ""));
    }

    /// The rows its text takes at this width. A long comment scrolls inside, to stay near its line.
    pub fn rows(&self, width: usize, most: usize) -> usize {
        let rows = self.area.view().measure(width as u32, u32::from(u16::MAX)).map_or(1, |(rows, _)| rows as usize);
        rows.clamp(1, most.max(1))
    }
}

impl App {
    /// The rows the comment box takes. At most half of the page, so its line stays in sight.
    pub fn box_rows(&self) -> usize {
        let g = self.geometry();
        let width = g.margin.map_or(note_width(g.reader.width as usize), |m| m.width as usize - 2);
        self.writing.as_ref().map_or(1, |w| w.rows(width, g.reader.height as usize / 2))
    }

    /// What the comment box is made from.
    pub fn ui(&self) -> opentui::App {
        #[cfg(test)]
        if self.ui.is_none() {
            return crate::shot::terminal();
        }
        self.ui.clone().expect("set before the first key")
    }
}
