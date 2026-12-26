//! A run of lines of one change, with nothing between them: a `Code` view inside `LineNumbers`.

use crate::highlight::tokens;
use crate::look::Look;
use crate::model::{Line, LineKind, Place};
use opentui::native::{TextView, Viewport};
use opentui::prelude::*;
use opentui::widget::{Code, LineColor, LineNumbers, LineSign};

pub struct Piece {
    /// The place of its first line.
    pub first: Place,
    kinds: Vec<LineKind>,
    pub numbers: LineNumbers,
    code: Code,
}

fn spans(line: &Line, look: &Look, out: &mut Vec<Span<'static>>) {
    let mut last: Option<Style> = None;
    let mut text = String::new();
    for ((at, c), token) in line.text.chars().enumerate().zip(tokens(&line.text)) {
        let changed = line.changed.is_some_and(|(from, to)| (from..to).contains(&at));
        let word = if line.kind == LineKind::Added { look.added_word } else { look.removed_word };
        // Changed words drop their syntax colour, as in the app.
        let style =
            if changed { Style::new().fg(look.text).bg(word).bold() } else { Style::new().fg(look.token(token)) };
        if last.is_some_and(|l| l != style) {
            out.push(Span::styled(std::mem::take(&mut text), last.unwrap()));
        }
        last = Some(style);
        text.push(c);
    }
    if let Some(style) = last {
        out.push(Span::styled(text, style));
    }
}

impl Piece {
    pub fn new(app: &App, look: &Look, first: Place, lines: &[Line]) -> opentui::Result<Piece> {
        let code = Code::new(app).wrap(WrapMode::Word).fg(look.text).grow(1.0);
        code.set_code(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"));
        let mut styled = Vec::new();
        for (at, line) in lines.iter().enumerate() {
            if at > 0 {
                styled.push(Span::raw("\n"));
            }
            spans(line, look, &mut styled);
        }
        // `Code` colours text only through tree-sitter; our own spans go to the buffer under it.
        code.buffer().set_spans(&styled)?;
        let numbers = LineNumbers::new(app, &code).fg(look.quiet).gutter_min_width(6);
        for (at, line) in lines.iter().enumerate() {
            numbers.line_number(at as u32, line.number as u64);
        }
        let piece = Piece { first, kinds: lines.iter().map(|l| l.kind).collect(), numbers, code };
        for at in 0..lines.len() {
            piece.paint(look, at, false);
        }
        Ok(piece)
    }

    pub fn holds(&self, place: &Place) -> bool {
        self.first.same_change(place) && (self.first.line..self.first.line + self.kinds.len()).contains(&place.line)
    }

    /// Colours one line. Every line has both signs, or pieces without changes would get a narrower gutter.
    pub fn paint(&self, look: &Look, at: usize, here: bool) {
        let (sign, colour, fill) = match self.kinds[at] {
            LineKind::Added => (" +", look.plus, Some(look.added)),
            LineKind::Removed => (" −", look.minus, Some(look.removed)),
            LineKind::Context => ("  ", look.quiet, here.then_some(look.here)),
        };
        let sign = LineSign {
            before: if here { "▌" } else { " " }.into(),
            before_color: Some(look.mark),
            after: sign.into(),
            after_color: Some(colour),
        };
        self.numbers.line_sign(at as u32, sign);
        self.numbers.line_color(at as u32, LineColor::new(here.then_some(look.here), fill));
    }

    /// The lines shown on each row, after wrapping. The widget does not say, so a second view measures the text.
    fn rows(&self) -> opentui::Result<Vec<u32>> {
        let view = TextView::new(self.code.buffer())?;
        view.set_wrap(WrapMode::Word)?;
        let width = self.code.rect().width as u32;
        view.set_viewport(Viewport { x: 0, y: 0, width: width.max(1), height: 10_000 })?;
        Ok(view.lines(0, 10_000)?.iter().map(|l| l.source_line).collect())
    }

    /// The screen row a line starts on, in the latest frame.
    pub fn row_of(&self, line: usize) -> f64 {
        let at = (line - self.first.line) as u32;
        let above = self.rows().map_or(at as usize, |rows| rows.iter().take_while(|l| **l < at).count());
        self.numbers.rect().screen_y + above as f64
    }

    pub fn line_at(&self, screen_row: f64) -> Option<usize> {
        let row = (screen_row - self.numbers.rect().screen_y).floor();
        (row >= 0.0)
            .then(|| self.rows().ok()?.get(row as usize).copied())
            .flatten()
            .map(|l| self.first.line + l as usize)
    }
}
