//! A theme made from the terminal's own colours: the same background and text, with quiet fills mixed from them.

use crate::looks::{Look, OWN, Palette, Theme};
use opentui::style::Color;
use opentui::term::TerminalPalette;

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

/// How many of the terminal's palette colours to ask for: black, then the six.
pub const ASKED: u16 = 7;

impl Terminal {
    /// From what the terminal answered. None unless it answered everything.
    pub fn of(palette: &TerminalPalette) -> Option<Terminal> {
        let rgb = |c: Color| (c.r, c.g, c.b);
        let mut six = [(0, 0, 0); 6];
        for (at, slot) in six.iter_mut().enumerate() {
            *slot = rgb((*palette.colors.get(at + 1)?)?);
        }
        Some(Terminal { text: rgb(palette.foreground?), ground: rgb(palette.background?), six })
    }

    pub fn theme(&self) -> Theme {
        let Terminal { text, ground, six: [red, green, yellow, blue, magenta, cyan] } = *self;
        let dark = light(ground) < light(text);
        let rgb = |c: Rgb| Color::rgb(c.0, c.1, c.2);
        let (added, removed) = (mix(ground, green, 0.2), mix(ground, red, 0.2));
        let (panel, here) = (mix(ground, text, 0.06), mix(ground, text, 0.14));
        let fills = [ground, panel, here, added, removed];
        let word = |c| mix(ground, c, 0.42);
        let read = |c| rgb(readable(c, &fills, dark));
        let mark = readable(blue, &[ground], dark);
        let strong = readable(text, &[ground, panel, here, added, removed, word(green), word(red)], dark);
        let p = Palette {
            // The terminal keeps drawing its own background, transparency included.
            ground: OWN,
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
            kind: read(cyan),
        };
        Theme { look: Look::Terminal, p }
    }
}
