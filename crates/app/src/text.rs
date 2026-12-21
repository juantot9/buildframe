//! Measuring, cutting and wrapping text by terminal cells.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn width(text: &str) -> u16 {
    text.width() as u16
}

pub fn files(count: usize) -> String {
    if count == 1 { "1 file".into() } else { format!("{count} files") }
}

/// Cuts from the end, or from the start for paths, so the useful part stays.
pub fn fit(text: &str, room: u16, keep_end: bool) -> String {
    if width(text) <= room {
        return text.into();
    }
    if room == 0 {
        return String::new();
    }
    let mut out: Vec<char> = Vec::new();
    let mut used = 1;
    let chars: Vec<char> = if keep_end { text.chars().rev().collect() } else { text.chars().collect() };
    for c in chars {
        used += c.width().unwrap_or(0) as u16;
        if used > room {
            break;
        }
        out.push(c);
    }
    out.push('…');
    if keep_end { out.iter().rev().collect() } else { out.iter().collect() }
}

/// Where a long line continues: after a space when there is one in the last third.
pub fn breaks(chars: &[char], room: usize, hanging: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0;
    loop {
        let room = if from == 0 { room } else { room - hanging.min(room / 2) };
        let mut used = 0;
        let fits = chars[from..].iter().take_while(|c| {
            used += c.width().unwrap_or(0);
            used <= room
        });
        let end = from + fits.count();
        if end >= chars.len() || end == from {
            out.push((from, chars.len()));
            return out;
        }
        let space = (from + (end - from) * 2 / 3..end).rev().find(|i| chars[*i] == ' ');
        let to = space.map_or(end, |i| i + 1);
        out.push((from, to));
        from = to;
    }
}

pub fn wrap(text: &str, room: usize) -> Vec<String> {
    let room = room.max(8);
    let mut out = vec![String::new()];
    for word in text.split(' ') {
        let mut word = word.to_string();
        let last = out.last_mut().unwrap();
        if !last.is_empty() && last.width() + 1 + word.width() <= room {
            last.push(' ');
            last.push_str(&word);
            continue;
        }
        if !last.is_empty() {
            out.push(String::new());
        }
        while word.width() > room {
            let mut used = 0;
            let cut = word.char_indices().find(|(_, c)| {
                used += c.width().unwrap_or(0);
                used > room
            });
            let rest = word.split_off(cut.map_or(word.len(), |(at, _)| at));
            *out.last_mut().unwrap() = word;
            out.push(String::new());
            word = rest;
        }
        *out.last_mut().unwrap() = word;
    }
    out
}

/// The local day of a moment, short.
pub fn day(at: i64) -> String {
    use chrono::{Local, TimeZone};
    Local.timestamp_millis_opt(at).single().map_or_else(String::new, |t| t.format("%-d %b %Y").to_string())
}

/// The time of a moment today, or its day before that. Never wider than six cells.
pub fn when(at: i64) -> String {
    use chrono::{Local, TimeZone};
    let today = Local::now().date_naive();
    match Local.timestamp_millis_opt(at).single() {
        Some(t) if at != 0 && t.date_naive() != today => t.format("%-d %b").to_string(),
        _ => clock(at),
    }
}

/// The local time of a moment, as people say it.
pub fn clock(at: i64) -> String {
    use chrono::{Local, TimeZone};
    if at == 0 {
        return "now  ".into();
    }
    Local.timestamp_millis_opt(at).single().map_or_else(|| "--:--".into(), |t| t.format("%H:%M").to_string())
}
