//! Turns part of the session into rows of a page. Every layout reads the same page.

use crate::highlight::{Token, tokens};
use crate::model::*;
use unicode_width::UnicodeWidthChar;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    File(usize, usize),
    Step(usize),
    /// Only what is not reviewed yet.
    Left(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Title,
    Text,
    Quiet,
    Note,
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub text: String,
    pub token: Token,
    pub changed: bool,
}

#[derive(Clone, Debug)]
pub enum Body {
    Blank,
    Say(String, Tone),
    FileHead(usize),
    Contents(usize),
    Label(String),
    /// `alone`: the whole change is new or gone, so a fill would say nothing.
    Code { kind: LineKind, number: Option<usize>, pieces: Vec<Piece>, alone: bool },
    Note(String, Tone),
    Folded(usize),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub place: Option<Place>,
    /// The first row of its line; the rest are wrapped text or a comment.
    pub starts: bool,
    pub body: Body,
}

fn row(body: Body) -> Row {
    Row { place: None, starts: false, body }
}

/// Columns before the code: marker, line number, sign and gaps.
pub const GUTTER: usize = 9;

pub struct Page<'a> {
    pub session: &'a Session,
    pub scope: Scope,
    pub width: usize,
    /// Comments go in a side margin, so they take no rows here.
    pub margin: bool,
    pub writing: Option<Place>,
}

impl Page<'_> {
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        let (step, only) = match self.scope {
            Scope::File(step, file) => (step, Some(file)),
            Scope::Step(step) | Scope::Left(step) => (step, None),
        };
        let Some(current) = self.session.steps.get(step) else {
            return rows;
        };
        if current.files.is_empty() {
            self.no_code(current, &mut rows);
            return rows;
        }
        if let Some(file) = only {
            self.file(step, file, &mut rows);
            return rows;
        }
        if self.scope == Scope::Step(step) {
            self.opening(step, current, &mut rows);
        }
        let mut folded = Vec::new();
        for file in 0..current.files.len() {
            if matches!(self.scope, Scope::Left(_)) && self.session.is_reviewed(step, file) {
                folded.push(file);
                continue;
            }
            if !rows.is_empty() {
                rows.extend([row(Body::Blank), row(Body::Blank)]);
            }
            rows.push(row(Body::FileHead(file)));
            rows.push(row(Body::Blank));
            self.file(step, file, &mut rows);
        }
        if matches!(self.scope, Scope::Left(_)) {
            if folded.len() == current.files.len() {
                rows.push(row(Body::Say("Nothing left to review in this Step.".into(), Tone::Title)));
                rows.push(row(Body::Say("Space goes to the next change you have not reviewed.".into(), Tone::Quiet)));
            }
            if !folded.is_empty() {
                rows.extend([row(Body::Blank), row(Body::Blank)]);
                rows.push(row(Body::Say("Reviewed".into(), Tone::Quiet)));
                rows.extend(folded.into_iter().map(|file| row(Body::Folded(file))));
            }
        }
        rows
    }

    fn no_code(&self, step: &Step, rows: &mut Vec<Row>) {
        let say = |text: &str, tone| wrap(text, self.width.min(76)).into_iter().map(move |t| row(Body::Say(t, tone)));
        if let Some(answer) = &step.answer {
            rows.extend(say("You asked from BuildFrame", Tone::Quiet));
            rows.extend(say(&step.title, Tone::Title));
            rows.push(row(Body::Blank));
            rows.extend(say("The agent answered", Tone::Quiet));
            rows.extend(say(answer, Tone::Text));
            rows.push(row(Body::Blank));
        }
        let ending = if step.working { "The agent is working. No code has changed yet." } else { "No code changed in this Step." };
        rows.extend(say(ending, Tone::Quiet));
    }

    fn opening(&self, step: usize, current: &Step, rows: &mut Vec<Row>) {
        rows.extend(wrap(&current.title, self.width.min(76)).into_iter().map(|t| row(Body::Say(t, Tone::Title))));
        let (added, removed) = current.size();
        let left = self.session.left_in(step);
        rows.push(row(Body::Say(
            format!("{} · {} · +{added} −{removed} · {left} left to review", current.time, files(current.files.len()), ),
            Tone::Quiet,
        )));
        rows.push(row(Body::Blank));
        let shown = if current.files.len() > 12 { 8 } else { current.files.len() };
        rows.extend((0..shown).map(|file| row(Body::Contents(file))));
        if shown < current.files.len() {
            rows.push(row(Body::Say(format!("and {} more; Tab lists them all", current.files.len() - shown), Tone::Quiet)));
        }
    }

    fn file(&self, step: usize, file: usize, rows: &mut Vec<Row>) {
        let Some(current) = self.session.steps[step].files.get(file) else { return };
        if current.changes.is_empty() {
            let place = Some(Place::start(step, file));
            let text = format!("This is a {} file, so there is no code to show.", current.status);
            rows.push(Row { place, starts: true, body: Body::Say(text, Tone::Quiet) });
            return;
        }
        for (index, change) in current.changes.iter().enumerate() {
            if index > 0 {
                rows.push(row(Body::Blank));
            }
            if !change.label.is_empty() {
                rows.push(row(Body::Label(change.label.clone())));
            }
            let alone = change.lines.iter().all(|l| l.kind == change.lines[0].kind);
            for (at, line) in change.lines.iter().enumerate() {
                self.line(line, Place { step, file, change: index, line: at }, alone, rows);
            }
        }
    }

    fn line(&self, line: &Line, place: Place, alone: bool, rows: &mut Vec<Row>) {
        let classes = tokens(&line.text);
        let chars: Vec<char> = line.text.chars().collect();
        let room = self.width.saturating_sub(GUTTER + 1).max(12);
        let indent = chars.iter().take_while(|c| **c == ' ').count().min(room / 3);
        for (index, (from, to)) in breaks(&chars, room, indent + 2).into_iter().enumerate() {
            let mut pieces: Vec<Piece> = Vec::new();
            if index > 0 {
                pieces.push(Piece { text: " ".repeat(indent + 2), token: Token::Plain, changed: false });
            }
            for at in from..to {
                let token = classes.get(at).copied().unwrap_or(Token::Plain);
                let changed = line.changed.is_some_and(|(a, b)| (a..b).contains(&at));
                match pieces.last_mut() {
                    Some(last) if last.token == token && last.changed == changed => last.text.push(chars[at]),
                    _ => pieces.push(Piece { text: chars[at].to_string(), token, changed }),
                }
            }
            let body = Body::Code { kind: line.kind, number: (index == 0).then_some(line.number), pieces, alone };
            rows.push(Row { place: Some(place), starts: index == 0, body });
        }
        if !self.margin {
            let notes = self.note(place, self.width.saturating_sub(GUTTER + 2).min(76));
            if !notes.is_empty() {
                rows.push(Row { place: Some(place), starts: false, body: Body::Note(String::new(), Tone::Note) });
                rows.extend(notes.into_iter().map(|(text, tone)| Row { place: Some(place), starts: false, body: Body::Note(text, tone) }));
                rows.push(Row { place: Some(place), starts: false, body: Body::Note(String::new(), Tone::Note) });
            }
        }
    }

    /// A comment as wrapped lines, wherever it is drawn.
    pub fn note(&self, place: Place, width: usize) -> Vec<(String, Tone)> {
        let Some(comment) = self.session.comments.get(&place) else { return vec![] };
        let writing = self.writing == Some(place);
        let mut out = Vec::new();
        let state = if writing { "✎ Your comment · saved as you type".to_string() } else { format!("{} Your comment · {}", comment.state.glyph(), comment.state.words()) };
        out.push((state, Tone::Note));
        let text = if writing { format!("{}▏", comment.text) } else { comment.text.clone() };
        for part in text.split('\n') {
            out.extend(wrap(part, width).into_iter().map(|t| (t, Tone::Text)));
        }
        if let Some(original) = &comment.original {
            out.extend(wrap(&format!("Code changed. It was: {original}"), width).into_iter().map(|t| (t, Tone::Quiet)));
        }
        if let Some(answer) = &comment.answer {
            out.push((String::new(), Tone::Text));
            out.push(("Agent".into(), Tone::Quiet));
            out.extend(wrap(answer, width).into_iter().map(|t| (t, Tone::Text)));
        }
        out
    }
}

/// Where a long line continues: after a space when there is one in the last third.
fn breaks(chars: &[char], room: usize, hanging: usize) -> Vec<(usize, usize)> {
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

pub fn files(count: usize) -> String {
    if count == 1 { "1 file".into() } else { format!("{count} files") }
}

pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(8);
    let size = |s: &str| s.chars().map(|c| c.width().unwrap_or(0)).sum::<usize>();
    let mut out = vec![String::new()];
    for word in text.split(' ') {
        let mut word = word.to_string();
        let last = out.last_mut().unwrap();
        if !last.is_empty() && size(last) + 1 + size(&word) <= width {
            last.push(' ');
            last.push_str(&word);
            continue;
        }
        if !last.is_empty() {
            out.push(String::new());
        }
        while size(&word) > width {
            let (mut used, mut cut) = (0, 0);
            for (at, c) in word.char_indices() {
                used += c.width().unwrap_or(0);
                if used > width {
                    break;
                }
                cut = at + c.len_utf8();
            }
            let rest = word.split_off(cut);
            *out.last_mut().unwrap() = word;
            out.push(String::new());
            word = rest;
        }
        *out.last_mut().unwrap() = word;
    }
    out
}
