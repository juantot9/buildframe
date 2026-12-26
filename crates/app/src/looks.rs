//! The looks. A look lends colour, density and one signature detail; it never changes how things work.

use crate::highlight::Token;
use opentui::style::{Color, Style};

/// The terminal's own text or background colour, whichever this is used for.
pub const OWN: Color = Color::DEFAULT_FOREGROUND;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Timetable,
    Edition,
    Airport,
    Terminal,
}

/// In the order the Theme setting offers them; the last one is the user's own.
pub const LOOKS: [Look; 4] = [Look::Terminal, Look::Edition, Look::Timetable, Look::Airport];

fn named(name: &str) -> Look {
    match name.trim().to_lowercase().as_str() {
        "timetable" => Look::Timetable,
        "airport signs" => Look::Airport,
        "your terminal" => Look::Terminal,
        _ => Look::Edition,
    }
}

/// A theme file: `from`, `background`, and any roles to replace. Bad lines are reported, not fatal.
pub fn read_theme(text: &str) -> (Theme, Vec<String>) {
    let pairs: Vec<(usize, &str, &str)> = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with("# ") && l.trim() != "#")
        .filter_map(|(at, l)| l.split_once('=').map(|(k, v)| (at + 1, k.trim(), v.trim())))
        .collect();
    let find = |key: &str| pairs.iter().find(|(_, k, _)| *k == key).map_or("", |(_, _, v)| v);
    let mut theme = Theme::new(named(find("from")), find("background") != "light", true);
    let mut problems = Vec::new();
    for (line, key, value) in pairs.iter().filter(|(_, k, _)| !matches!(*k, "from" | "background")) {
        let colour = value.strip_prefix('#').filter(|v| v.len() == 6).and_then(|v| u32::from_str_radix(v, 16).ok());
        match (theme.p.role(key), colour) {
            (Some(role), Some(colour)) => *role = hex(colour),
            (None, _) => problems.push(format!("Your theme, line {line}: there is no role called {key}")),
            (_, None) => problems.push(format!("Your theme, line {line}: write the colour like #1A2B3C")),
        }
    }
    (theme, problems)
}

/// Colours by role. `mark` fills "you are here"; `ink` is the same idea as text.
#[derive(Clone, Copy)]
pub struct Palette {
    pub ground: Color,
    pub panel: Color,
    pub text: Color,
    pub quiet: Color,
    pub rule: Color,
    pub mark: Color,
    pub on_mark: Color,
    pub ink: Color,
    pub here: Color,
    pub added: Color,
    pub added_word: Color,
    pub removed: Color,
    pub removed_word: Color,
    pub plus: Color,
    pub minus: Color,
    pub note: Color,
    pub keyword: Color,
    pub string: Color,
    pub number: Color,
    pub call: Color,
    pub kind: Color,
}

impl Palette {
    fn role(&mut self, name: &str) -> Option<&mut Color> {
        Some(match name {
            "ground" => &mut self.ground,
            "panel" => &mut self.panel,
            "text" => &mut self.text,
            "quiet" => &mut self.quiet,
            "rule" => &mut self.rule,
            "mark" => &mut self.mark,
            "on_mark" => &mut self.on_mark,
            "ink" => &mut self.ink,
            "here" => &mut self.here,
            "added" => &mut self.added,
            "added_word" => &mut self.added_word,
            "removed" => &mut self.removed,
            "removed_word" => &mut self.removed_word,
            "plus" => &mut self.plus,
            "minus" => &mut self.minus,
            "note" => &mut self.note,
            "keyword" => &mut self.keyword,
            "string" => &mut self.string,
            "number" => &mut self.number,
            "call" => &mut self.call,
            "type" => &mut self.kind,
            _ => return None,
        })
    }
}

const fn hex(value: u32) -> Color {
    Color::hex(value)
}

const fn palette(v: [u32; 21]) -> Palette {
    Palette {
        ground: hex(v[0]),
        panel: hex(v[1]),
        text: hex(v[2]),
        quiet: hex(v[3]),
        rule: hex(v[4]),
        mark: hex(v[5]),
        on_mark: hex(v[6]),
        ink: hex(v[7]),
        here: hex(v[8]),
        added: hex(v[9]),
        added_word: hex(v[10]),
        removed: hex(v[11]),
        removed_word: hex(v[12]),
        plus: hex(v[13]),
        minus: hex(v[14]),
        note: hex(v[15]),
        keyword: hex(v[16]),
        string: hex(v[17]),
        number: hex(v[18]),
        call: hex(v[19]),
        kind: hex(v[20]),
    }
}

const TIMETABLE_LIGHT: Palette = palette([
    0xFFFFFF, 0xF2F5FB, 0x12203A, 0x52607A, 0xC5D0E4, 0x0B3BA6, 0xFFFFFF, 0x0B3BA6, 0xDCE7FC, 0xE6F5EA, 0xB5E2C1,
    0xFCE9E8, 0xF5C0BC, 0x17612F, 0x9C221C, 0x7A3A00, 0x0B3BA6, 0x17612F, 0x8A4B00, 0x5B2A9B, 0x005F6B,
]);
const TIMETABLE_DARK: Palette = palette([
    0x0A1836, 0x0F2147, 0xEEF3FF, 0xA6B6DA, 0x2F4778, 0xF2F6FF, 0x0A1836, 0xFFFFFF, 0x1D3870, 0x0D3440, 0x17614F,
    0x3A1F40, 0x77334F, 0x7FE0A8, 0xFFA3A3, 0xFFCF87, 0x8FBCFF, 0x93DDB0, 0xFFCF87, 0xD0B5FF, 0x7FDCE8,
]);
const EDITION_LIGHT: Palette = palette([
    0xF8F4EA, 0xF0EADB, 0x2A2420, 0x685C4E, 0xD8CDB8, 0xA8231C, 0xFFFFFF, 0xA8231C, 0xEBE1CB, 0xE5EDD2, 0xC2D79C,
    0xF6DFD2, 0xEDB8A2, 0x3F5A14, 0x98241B, 0xA8231C, 0x5A3E85, 0x46600F, 0x8A4A08, 0x1F5673, 0x0F5F57,
]);
const EDITION_DARK: Palette = palette([
    0x1C1815, 0x26211C, 0xEDE4D3, 0xB0A28D, 0x453C33, 0xFF8A73, 0x1C1815, 0xFF9C88, 0x352D25, 0x29311C, 0x4B602A,
    0x3E231D, 0x7A3A2A, 0xB9D486, 0xFF9C88, 0xFF9C88, 0xCDB2F2, 0xB9D486, 0xF0B96B, 0x92C8E4, 0x84D3C5,
]);
const AIRPORT_LIGHT: Palette = palette([
    0xFFFFFF, 0xF4F4F4, 0x111111, 0x585858, 0xD2D2D2, 0xFFC917, 0x111111, 0x111111, 0xFFF1B8, 0xE6F5EA, 0xB5E2C1,
    0xFCE9E8, 0xF5C0BC, 0x17612F, 0x9C221C, 0x111111, 0x1F4E8C, 0x17612F, 0x8A4B00, 0x6B2C91, 0x005F6B,
]);
const AIRPORT_DARK: Palette = palette([
    0x141414, 0x1F1F1F, 0xF5F5F5, 0xADADAD, 0x3D3D3D, 0xFFC917, 0x111111, 0xFFC917, 0x3B3313, 0x15301E, 0x25603A,
    0x3A1D1D, 0x7A3333, 0x8FDDA8, 0xFFA09A, 0xF5F5F5, 0x9CC4F5, 0x8FDDA8, 0xF2B66D, 0xD3B0F0, 0x84D9E2,
]);
const TERMINAL: Palette = Palette {
    ground: OWN,
    panel: OWN,
    text: OWN,
    quiet: OWN,
    rule: Color::BRIGHT_BLACK,
    mark: OWN,
    on_mark: OWN,
    ink: OWN,
    here: OWN,
    added: OWN,
    added_word: OWN,
    removed: OWN,
    removed_word: OWN,
    plus: Color::GREEN,
    minus: Color::RED,
    note: Color::YELLOW,
    keyword: OWN,
    string: OWN,
    number: OWN,
    call: OWN,
    kind: OWN,
};
const PLAIN: Palette = Palette { rule: OWN, plus: OWN, minus: OWN, note: OWN, ..TERMINAL };

#[derive(Clone, Copy)]
pub struct Theme {
    pub look: Look,
    pub p: Palette,
}

impl Theme {
    pub fn new(look: Look, dark: bool, colour: bool) -> Self {
        let p = match (colour, look, dark) {
            (false, ..) => PLAIN,
            (_, Look::Timetable, false) => TIMETABLE_LIGHT,
            (_, Look::Timetable, true) => TIMETABLE_DARK,
            (_, Look::Edition, false) => EDITION_LIGHT,
            (_, Look::Edition, true) => EDITION_DARK,
            (_, Look::Airport, false) => AIRPORT_LIGHT,
            (_, Look::Airport, true) => AIRPORT_DARK,
            (_, Look::Terminal, _) => TERMINAL,
        };
        Theme { look, p }
    }
    /// No fills of our own: emphasis must come from bold, underline and reverse.
    pub fn bare(&self) -> bool {
        self.p.panel == OWN
    }
    pub fn base(&self) -> Style {
        Style::new().fg(self.p.text).bg(self.p.ground)
    }
    pub fn text(&self) -> Style {
        Style::new().fg(self.p.text)
    }
    pub fn bold(&self) -> Style {
        self.text().bold()
    }
    pub fn quiet(&self) -> Style {
        let style = Style::new().fg(self.p.quiet);
        if self.bare() { style.dim() } else { style }
    }
    pub fn rule(&self) -> Style {
        Style::new().fg(self.p.rule)
    }
    pub fn ink(&self) -> Style {
        Style::new().fg(self.p.ink).bold()
    }
    pub fn note(&self) -> Style {
        Style::new().fg(self.p.note)
    }
    /// The filled "you are here" sign.
    pub fn mark(&self) -> Style {
        let style = Style::new().fg(self.p.on_mark).bg(self.p.mark).bold();
        if self.bare() { style.inverse() } else { style }
    }
    /// Words that a search found.
    pub fn found(&self) -> Style {
        Style::new().fg(self.p.note).bg(self.p.ground).inverse()
    }
    /// Text selected with the mouse.
    pub fn selected(&self) -> Style {
        if self.bare() { Style::new().inverse() } else { Style::new().fg(self.p.on_mark).bg(self.p.mark) }
    }
    pub fn here(&self) -> Style {
        Style::new().bg(self.p.here)
    }
    pub fn token(&self, token: Token) -> Style {
        match token {
            Token::Plain => self.text(),
            Token::Keyword => Style::new().fg(self.p.keyword),
            Token::Text => Style::new().fg(self.p.string),
            Token::Number => Style::new().fg(self.p.number),
            Token::Call => Style::new().fg(self.p.call),
            Token::Type => Style::new().fg(self.p.kind),
            Token::Remark => self.quiet(),
        }
    }
}
