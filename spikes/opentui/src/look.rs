//! Colours, for a dark and a light terminal.

use crate::highlight::Token;
use opentui::prelude::*;

#[derive(Clone, Copy)]
pub struct Look {
    pub text: Color,
    pub quiet: Color,
    pub mark: Color,
    pub note: Color,
    pub panel: Color,
    pub here: Color,
    pub plus: Color,
    pub minus: Color,
    pub added: Color,
    pub removed: Color,
    pub added_word: Color,
    pub removed_word: Color,
    keyword: Color,
    string: Color,
    number: Color,
    call: Color,
}

impl Look {
    /// OpenTUI's theme for this mode, but the terminal keeps drawing its own background.
    pub fn theme(mode: ThemeMode) -> Theme {
        Theme { background: Color::TRANSPARENT, ..Theme::for_mode(mode) }
    }

    pub fn of(mode: ThemeMode) -> Look {
        let hex = Color::hex;
        if mode == ThemeMode::Light {
            Look {
                text: hex(0x24292f),
                quiet: hex(0x59636e),
                mark: hex(0x0550ae),
                note: hex(0x7d4e00),
                panel: hex(0xf0f2f4),
                here: hex(0xdde3ea),
                plus: hex(0x116329),
                minus: hex(0xa40e26),
                added: hex(0xdafbe1),
                removed: hex(0xffebe9),
                added_word: hex(0xa5e8b5),
                removed_word: hex(0xffc4bf),
                keyword: hex(0x8250df),
                string: hex(0x0a5c2b),
                number: hex(0x7d4e00),
                call: hex(0x0550ae),
            }
        } else {
            Look {
                text: hex(0xd8dee9),
                quiet: hex(0x9aa4b2),
                mark: hex(0x82aaff),
                note: hex(0xe5c07b),
                panel: hex(0x1f242c),
                here: hex(0x303845),
                plus: hex(0x8fd694),
                minus: hex(0xf28b8b),
                added: hex(0x17321f),
                removed: hex(0x3b1d20),
                added_word: hex(0x2f6b3e),
                removed_word: hex(0x7a3036),
                keyword: hex(0xc792ea),
                string: hex(0xa5d6a7),
                number: hex(0xe5c07b),
                call: hex(0x82aaff),
            }
        }
    }

    pub fn token(&self, token: Token) -> Color {
        match token {
            Token::Plain => self.text,
            Token::Keyword => self.keyword,
            Token::Text => self.string,
            Token::Number => self.number,
            Token::Remark => self.quiet,
            Token::Call => self.call,
        }
    }
}
