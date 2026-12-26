//! The user's own files: settings, and a theme.

use crate::config::{Config, SETTINGS};
use crate::looks::{Theme, read_theme};
use std::path::PathBuf;
use std::time::SystemTime;

/// Where people expect settings, which is not where sessions are kept.
fn folder() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(own) = var("BFRAME_HOME") {
        return own.join("config");
    }
    if cfg!(windows) {
        return var("APPDATA").unwrap_or_default().join("bframe");
    }
    var("XDG_CONFIG_HOME").unwrap_or_else(|| var("HOME").unwrap_or_default().join(".config")).join("bframe")
}

/// `name = value`, one per line. Anything it does not know is left alone, and the default stands.
pub fn parse_settings(text: &str) -> Config {
    let mut config = Config::default();
    for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
        if let Some(row) = SETTINGS.iter().find(|r| r.label.eq_ignore_ascii_case(name.trim())) {
            config.choose(row.setting, value.trim());
        }
    }
    config
}

pub fn write_settings(config: &Config) -> String {
    let mut out = String::from("# BuildFrame settings. Only what differs from the defaults is written here.\n");
    for row in SETTINGS.iter().filter(|r| config.changed(r.setting)) {
        out += &format!("{} = {}\n", row.label, row.options[config.get(row.setting)]);
    }
    out
}

pub fn read_settings() -> Config {
    parse_settings(&std::fs::read_to_string(folder().join("settings")).unwrap_or_default())
}

pub fn save_settings(config: &Config) -> std::io::Result<()> {
    std::fs::create_dir_all(folder())?;
    // Written aside and renamed, so a crash never leaves half a file.
    let next = folder().join("settings.new");
    std::fs::write(&next, write_settings(config))?;
    std::fs::rename(next, folder().join("settings"))
}

const TEMPLATE: &str = "\
# Your own BuildFrame theme. Start from one, then change only what you want.
# Save this file while BuildFrame is open to see it change.
from = Timetable
background = dark

# Roles: ground panel text quiet rule mark on_mark ink here added added_word
# removed removed_word plus minus note keyword string number call type
mark = #A6E3A1
on_mark = #14161C
ink = #A6E3A1
";

#[derive(Default)]
pub struct MyTheme {
    pub theme: Option<Theme>,
    pub problem: Option<String>,
    saved: Option<SystemTime>,
}

impl MyTheme {
    /// Reads the file again when it was saved. True when it changed.
    pub fn read(&mut self) -> bool {
        let path = folder().join("theme");
        let saved = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if saved == self.saved {
            return false;
        }
        self.saved = saved;
        if let Ok(text) = std::fs::read_to_string(path) {
            let (theme, problems) = read_theme(&text);
            self.theme = Some(theme);
            self.problem = problems.into_iter().next();
        }
        true
    }
    /// Makes the file the first time, and says where it is.
    pub fn start(&mut self) -> Option<String> {
        let path = folder().join("theme");
        if !path.exists() {
            let made = std::fs::create_dir_all(folder()).and_then(|()| std::fs::write(&path, TEMPLATE));
            if let Err(why) = made {
                return Some(format!("Your theme file could not be made: {why}"));
            }
        }
        self.read();
        self.problem.clone().or_else(|| Some(format!("Your theme is {}", path.display())))
    }
}
