//! What happens as time passes: notices leave, typing is saved, the theme file is read again, glides end.

use crate::app::App;
use crate::config::Setting;
use std::time::{Duration, Instant};

const NOTICE_FOR: Duration = Duration::from_secs(5);
/// How often the user's own theme file is looked at, while that theme is on.
const THEME_EVERY: Duration = Duration::from_millis(500);

impl App {
    /// OpenTUI's clock, which tests move by hand. A screen drawn alone uses the real one.
    pub fn now(&self) -> Instant {
        self.ui.as_ref().map_or_else(Instant::now, |ui| ui.now())
    }
    pub fn since(&self, then: Instant) -> Duration {
        self.now().saturating_duration_since(then)
    }

    /// How long until `tick` has something to do, if no key comes first.
    pub fn next_tick(&self) -> Option<Duration> {
        let notice = self.noticed.as_ref().map(|(_, since)| NOTICE_FOR.saturating_sub(self.since(*since)));
        let theme = self.config.is(Setting::Theme, "My theme").then_some(THEME_EVERY);
        [notice, theme, self.save_due(), self.pull_due()]
            .into_iter()
            .flatten()
            .min()
            .map(|wait| wait + Duration::from_millis(1))
    }

    /// Time passing.
    pub fn tick(&mut self) {
        self.save_after_pause();
        self.pull_on();
        match (&self.notice, &self.noticed) {
            (Some(now), Some((shown, since))) if now == shown => {
                if self.since(*since) > NOTICE_FOR {
                    (self.notice, self.noticed) = (None, None);
                }
            }
            (Some(now), _) => self.noticed = Some((now.clone(), self.now())),
            (None, _) => self.noticed = None,
        }
        if self.config.is(Setting::Theme, "My theme") && self.mine.read() {
            self.notice = self.mine.problem.clone();
        }
        if self.lag().abs() < 0.5 {
            self.glide = None;
        }
    }
}
