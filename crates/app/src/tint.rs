//! Sizes in colour: `+12` and `−3` wear the colours of the lines they count.

use crate::looks::Theme;
use crate::view::Span;
use ratatui::style::Style;

/// The same words, with every size in its colour and the rest in `base`. Nothing changed stays quiet.
pub fn sizes(t: &Theme, base: Style, text: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for word in text.split_inclusive(' ') {
        let colour = |sign: char| {
            let count = word.trim_end().strip_prefix(sign)?;
            (count != "0" && !count.is_empty() && count.bytes().all(|b| b.is_ascii_digit())).then_some(())
        };
        let style = match (colour('+'), colour('−')) {
            (Some(()), _) => Style::new().fg(t.p.plus),
            (_, Some(())) => Style::new().fg(t.p.minus),
            _ => base,
        };
        match out.last_mut() {
            Some((last, same)) if *same == style => last.push_str(word),
            _ => out.push((word.into(), style)),
        }
    }
    out
}
