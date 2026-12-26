//! A comment is saved while it is typed: after a short pause, and at once when the person leaves it.
//! Saving on every key wrote the database with a full sync on the screen's thread, and made every
//! window read the whole session again, once a key.
//!
//! Nothing is lost on screen while a save waits: news read meanwhile keeps the comment being typed
//! (`App::refresh`). Sending happens only after the comment was left, so it is saved before it is sent.

use crate::app::App;
use std::time::Duration;

const PAUSE: Duration = Duration::from_millis(300);

impl App {
    /// The comment under the cursor changed; it is saved after a pause in typing.
    pub fn typed(&mut self) {
        self.typing = Some(self.now());
    }
    /// How long until what was typed is due to be saved.
    pub fn save_due(&self) -> Option<Duration> {
        self.typing.map(|since| PAUSE.saturating_sub(self.since(since)))
    }
    /// Saves the comment if the person stopped typing a moment ago.
    pub fn save_after_pause(&mut self) {
        if self.typing.is_some_and(|since| self.since(since) >= PAUSE) {
            self.save_typed();
        }
    }
    /// Saves what was typed and not saved yet.
    pub fn save_typed(&mut self) {
        if self.typing.take().is_some() {
            crate::input::keep_comment(self);
        }
    }
}
