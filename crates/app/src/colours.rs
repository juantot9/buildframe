//! A theme made from the terminal's own colours: the same background and text, with quiet fills mixed from them.

use crate::looks::{Look, Palette, Theme};
use ratatui::style::Color;

pub type Rgb = (u8, u8, u8);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Terminal {
    pub text: Rgb,
    pub ground: Rgb,
    /// Red, green, yellow, blue, magenta, cyan.
    pub six: [Rgb; 6],
}

/// Two known schemes, for frames drawn without a terminal.
#[cfg(test)]
pub const SAMPLE_DARK: Terminal = Terminal {
    text: (205, 214, 244),
    ground: (30, 30, 46),
    six: [(243, 139, 168), (166, 227, 161), (249, 226, 175), (137, 180, 250), (245, 194, 231), (148, 226, 213)],
};
#[cfg(test)]
pub const SAMPLE_LIGHT: Terminal = Terminal {
    text: (101, 123, 131),
    ground: (253, 246, 227),
    six: [(220, 50, 47), (133, 153, 0), (181, 137, 0), (38, 139, 210), (211, 54, 130), (42, 161, 152)],
};

pub fn mix(a: Rgb, b: Rgb, share: f64) -> Rgb {
    let part = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * share).round() as u8;
    (part(a.0, b.0), part(a.1, b.1), part(a.2, b.2))
}

fn light(c: Rgb) -> f64 {
    let part = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(c.0) + 0.7152 * part(c.1) + 0.0722 * part(c.2)
}

pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (light(a), light(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Moves a colour away from the background, only as far as it must, to read on every fill.
fn readable(colour: Rgb, on: &[Rgb], dark: bool) -> Rgb {
    let far = if dark { (255, 255, 255) } else { (0, 0, 0) };
    (0..=20)
        .map(|step| mix(colour, far, step as f64 / 20.0))
        .find(|c| on.iter().all(|f| contrast(*c, *f) >= 4.6))
        .unwrap_or(far)
}

impl Terminal {
    pub fn theme(&self) -> Theme {
        let Terminal { text, ground, six: [red, green, yellow, blue, magenta, _] } = *self;
        let dark = light(ground) < light(text);
        let rgb = |c: Rgb| Color::Rgb(c.0, c.1, c.2);
        let (added, removed) = (mix(ground, green, 0.14), mix(ground, red, 0.14));
        let (panel, here) = (mix(ground, text, 0.06), mix(ground, text, 0.14));
        let fills = [ground, panel, here, added, removed];
        let word = |c| mix(ground, c, 0.32);
        let read = |c| rgb(readable(c, &fills, dark));
        let mark = readable(blue, &[ground], dark);
        let strong = readable(text, &[ground, panel, here, added, removed, word(green), word(red)], dark);
        let p = Palette {
            // The terminal keeps drawing its own background, transparency included.
            ground: Color::Reset,
            panel: rgb(panel),
            text: rgb(strong),
            quiet: read(mix(text, ground, 0.35)),
            rule: rgb(mix(ground, text, 0.28)),
            mark: rgb(mark),
            on_mark: rgb(if contrast(ground, mark) >= 4.5 {
                ground
            } else if dark {
                (0, 0, 0)
            } else {
                (255, 255, 255)
            }),
            ink: rgb(mark),
            here: rgb(here),
            added: rgb(added),
            added_word: rgb(word(green)),
            removed: rgb(removed),
            removed_word: rgb(word(red)),
            plus: read(green),
            minus: read(red),
            note: read(yellow),
            keyword: read(magenta),
            string: read(green),
            number: read(yellow),
            call: read(blue),
        };
        Theme { look: Look::Terminal, p }
    }
}

/// `rgb:1e1e/1e1e/2e2e` or `rgb:1e/1e/2e`, as terminals answer.
fn answer(reply: &str, code: &str) -> Option<Rgb> {
    let start = reply.find(&format!("\x1b]{code};rgb:"))? + code.len() + 7;
    let body: String = reply[start..].chars().take_while(|c| c.is_ascii_hexdigit() || *c == '/').collect();
    let mut parts = body.split('/').map(|p| u8::from_str_radix(p.get(..2)?, 16).ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

pub fn parse(reply: &str) -> Option<Terminal> {
    let mut six = [(0, 0, 0); 6];
    for (at, slot) in six.iter_mut().enumerate() {
        *slot = answer(reply, &format!("4;{}", at + 1))?;
    }
    Some(Terminal { text: answer(reply, "10")?, ground: answer(reply, "11")?, six })
}

/// Asks the terminal, in raw mode and before anything else reads keys. Gives up after 200 ms.
#[cfg(unix)]
pub fn ask() -> Option<Terminal> {
    use std::io::Write;
    use std::time::{Duration, Instant};
    let mut out = std::io::stdout();
    let six: String = (1..=6).map(|n| format!("\x1b]4;{n};?\x07")).collect();
    // The last question is one every terminal answers, so we know when to stop.
    write!(out, "\x1b]10;?\x07\x1b]11;?\x07{six}\x1b[c").ok()?;
    out.flush().ok()?;
    let mut reply = Vec::new();
    let end = Instant::now() + Duration::from_millis(200);
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        let mut wait = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
        let mut buffer = [0u8; 1024];
        // SAFETY: one valid pollfd, and a buffer of the length given.
        let read = unsafe {
            if libc::poll(&mut wait, 1, left.as_millis() as i32) <= 0 {
                break;
            }
            libc::read(0, buffer.as_mut_ptr().cast(), buffer.len())
        };
        if read <= 0 {
            break;
        }
        reply.extend_from_slice(&buffer[..read as usize]);
        let text = String::from_utf8_lossy(&reply);
        if text.rfind("\x1b[?").is_some_and(|at| text[at..].contains('c')) {
            break;
        }
    }
    parse(&String::from_utf8_lossy(&reply))
}

/// Asks the console, in raw mode and before anything else reads keys. Gives up after 200 ms.
/// ConPTY may answer `ESC [ c` before the terminal behind it does, so the end is all eight answers, not that one.
#[cfg(windows)]
pub fn ask() -> Option<Terminal> {
    use std::io::Write;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Console::{
        ENABLE_VIRTUAL_TERMINAL_INPUT, FlushConsoleInputBuffer, GetConsoleMode, GetStdHandle, INPUT_RECORD, KEY_EVENT,
        ReadConsoleInputW, STD_INPUT_HANDLE, SetConsoleMode,
    };
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    // SAFETY: GetStdHandle takes no pointers; the mode is a valid out-parameter.
    let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let mut mode = 0;
    if input.is_null() || input == INVALID_HANDLE_VALUE || unsafe { GetConsoleMode(input, &mut mode) } == 0 {
        return None;
    }
    // Without it the console turns the answers into key presses, or drops them.
    // SAFETY: a console handle, checked above.
    if unsafe { SetConsoleMode(input, mode | ENABLE_VIRTUAL_TERMINAL_INPUT) } == 0 {
        return None;
    }
    let mut out = std::io::stdout();
    let six: String = (1..=6).map(|n| format!("\x1b]4;{n};?\x07")).collect();
    let asked = write!(out, "\x1b]10;?\x07\x1b]11;?\x07{six}").and_then(|()| out.flush()).is_ok();
    let mut reply = String::new();
    let end = Instant::now() + Duration::from_millis(200);
    while let Some(left) = end.checked_duration_since(Instant::now()).filter(|_| asked) {
        // SAFETY: a console handle, a buffer of the length given and a valid count.
        let mut records: [INPUT_RECORD; 64] = unsafe { std::mem::zeroed() };
        let mut count = 0;
        let read = unsafe {
            WaitForSingleObject(input, left.as_millis() as u32) == WAIT_OBJECT_0
                && ReadConsoleInputW(input, records.as_mut_ptr(), records.len() as u32, &mut count) != 0
        };
        if !read {
            break;
        }
        for record in &records[..count as usize] {
            if u32::from(record.EventType) != KEY_EVENT {
                continue;
            }
            // SAFETY: EventType says this record holds a key event.
            let key = unsafe { record.Event.KeyEvent };
            let unit = unsafe { key.uChar.UnicodeChar };
            if key.bKeyDown != 0 && unit < 0x80 {
                reply.extend(std::iter::repeat_n(unit as u8 as char, key.wRepeatCount.max(1) as usize));
            }
        }
        if parse(&reply).is_some() {
            break;
        }
    }
    // A late or partial answer must not reach the app as keys.
    // SAFETY: a console handle, checked above.
    unsafe {
        FlushConsoleInputBuffer(input);
        SetConsoleMode(input, mode);
    }
    parse(&reply)
}

#[cfg(not(any(unix, windows)))]
pub fn ask() -> Option<Terminal> {
    None
}
