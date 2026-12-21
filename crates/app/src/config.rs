//! Everything the user can choose. The first option of each is the default.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    Diff,
    Page,
    Show,
    Panel,
    Comments,
    Spacing,
    LongLines,
    Motion,
    Theme,
    Ground,
    Keep,
}

pub struct Row {
    pub setting: Setting,
    pub label: &'static str,
    pub options: &'static [&'static str],
    pub help: &'static str,
}

pub const SETTINGS: &[Row] = &[
    Row {
        setting: Setting::Diff,
        label: "Changes",
        options: &["automatic", "inline", "side by side"],
        help: "Automatic goes side by side when there is room for it.",
    },
    Row {
        setting: Setting::Page,
        label: "Read",
        options: &["whole Step", "one file at a time"],
        help: "A whole Step puts small changes together on one page.",
    },
    Row {
        setting: Setting::Show,
        label: "Show",
        options: &["everything", "only what is left"],
        help: "Only what is left hides files you marked reviewed.",
    },
    Row {
        setting: Setting::Panel,
        label: "Steps and files",
        options: &["left", "right", "hidden"],
        help: "When hidden, Tab opens it over the code.",
    },
    Row {
        setting: Setting::Comments,
        label: "Comments",
        options: &["beside when they fit", "below the line"],
        help: "Beside keeps the code in one piece.",
    },
    Row {
        setting: Setting::Spacing,
        label: "Spacing",
        options: &["roomy", "compact"],
        help: "Compact fits more on the screen.",
    },
    Row {
        setting: Setting::LongLines,
        label: "Long lines",
        options: &["wrap", "cut"],
        help: "Cut keeps one row per line of code.",
    },
    Row {
        setting: Setting::Motion,
        label: "Motion",
        options: &["smooth", "instant"],
        help: "Smooth glides for a tenth of a second and never delays a key.",
    },
    Row {
        setting: Setting::Theme,
        label: "Theme",
        options: &["Your terminal", "Annotated edition", "Timetable", "Airport signs", "My theme"],
        help: "Your terminal uses its colours. My theme is a file you can edit.",
    },
    Row {
        setting: Setting::Ground,
        label: "Background",
        options: &["dark", "light"],
        help: "For the themes that have both.",
    },
    Row {
        setting: Setting::Keep,
        label: "Keep sessions",
        options: &["30 days", "90 days", "7 days", "forever"],
        help: "Counted from their last change. Pinned ones are always kept.",
    },
];

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Config {
    picks: [usize; 11],
}

impl Config {
    pub fn get(&self, setting: Setting) -> usize {
        self.picks[setting as usize]
    }
    /// Sets an option by its name. An unknown name changes nothing.
    pub fn choose(&mut self, setting: Setting, option: &str) {
        if let Some(at) = SETTINGS[setting as usize].options.iter().position(|o| o.eq_ignore_ascii_case(option)) {
            self.picks[setting as usize] = at;
        }
    }
    pub fn is(&self, setting: Setting, option: &str) -> bool {
        SETTINGS[setting as usize].options[self.get(setting)] == option
    }
    pub fn turn(&mut self, setting: Setting, by: isize) {
        let count = SETTINGS[setting as usize].options.len() as isize;
        self.picks[setting as usize] = (self.get(setting) as isize + by).rem_euclid(count) as usize;
    }
    /// How long sessions are kept, in days. None is forever.
    pub fn keep_days(&self) -> Option<u32> {
        SETTINGS[Setting::Keep as usize].options[self.get(Setting::Keep)].split(' ').next()?.parse().ok()
    }
    pub fn changed(&self, setting: Setting) -> bool {
        self.get(setting) != 0
    }
}
