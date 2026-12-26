//! Turns part of the session into rows of a page.

use crate::highlight::{Language, Token, tokens};
use crate::text::{breaks, day, files, wrap};
use buildframe_core::*;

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
    /// Quiet, with its sizes in colour.
    Facts,
    Note,
    /// This row of the comment box, which is drawn over the page.
    Box(usize),
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub text: String,
    pub token: Token,
    pub changed: bool,
}

/// One row of one line of code.
#[derive(Clone, Debug)]
pub struct Code {
    pub kind: LineKind,
    pub number: Option<usize>,
    /// The hanging indent, when the line goes on here, and then its characters.
    pub pieces: Vec<Piece>,
    /// The first of the line's characters shown here, and how many are.
    pub from: usize,
    pub count: usize,
    /// The line ends here.
    pub last: bool,
}

#[derive(Clone, Debug)]
pub enum Body {
    Blank,
    Say(String, Tone),
    FileHead(usize),
    /// A file, or a folder of files, with its share of the Step.
    Share(String, Vec<usize>, bool),
    Label(String),
    Code(Code),
    Split(Option<Code>, Option<Code>),
    Note(String, Tone),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub place: Option<Place>,
    /// Side by side, the old line that shares this row.
    pub other: Option<Place>,
    /// The first row of its line; the rest are wrapped text or a comment.
    pub starts: bool,
    pub body: Body,
}

impl Row {
    fn plain(body: Body) -> Row {
        Row { place: None, other: None, starts: false, body }
    }
    pub fn holds(&self, place: &Place) -> bool {
        self.place.as_ref() == Some(place) || self.other.as_ref() == Some(place)
    }
    pub fn in_change(&self, place: &Place) -> bool {
        self.place.is_some_and(|p| p.same_change(place))
    }
}

/// Columns before the code: line number, sign and gaps.
pub const GUTTER: usize = 9;

/// Room for a comment's text below its line, on a page this wide.
pub fn note_width(page: usize) -> usize {
    page.saturating_sub(GUTTER + 3).min(76)
}

pub struct Page<'a> {
    pub session: &'a Session,
    pub scope: Scope,
    pub width: usize,
    /// Comments go in a side margin, so they take no rows here.
    pub margin: bool,
    pub split: bool,
    pub roomy: bool,
    pub wrap: bool,
    /// The header has no room for the whole message, so the page starts with it.
    pub title: bool,
    /// The line whose comment is being written, and the rows its box takes.
    pub writing: Option<(Place, usize)>,
}

impl Page<'_> {
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        let (step, only) = match self.scope {
            Scope::File(step, file) => (step, Some(file)),
            Scope::Step(step) | Scope::Left(step) => (step, None),
        };
        let Some(current) = self.session.steps.get(step) else { return rows };
        if current.files.is_empty() {
            self.no_code(current, &mut rows);
            return rows;
        }
        if let Some(file) = only {
            self.file(step, file, &mut rows);
            return rows;
        }
        self.opening(step, current, &mut rows);
        let mut hidden = 0;
        for file in 0..current.files.len() {
            if matches!(self.scope, Scope::Left(_)) && self.session.is_reviewed(step, file) {
                hidden += 1;
                continue;
            }
            rows.push(Row::plain(Body::Blank));
            if self.roomy {
                rows.push(Row::plain(Body::Blank));
            }
            rows.push(Row::plain(Body::FileHead(file)));
            if self.roomy {
                rows.push(Row::plain(Body::Blank));
            }
            self.file(step, file, &mut rows);
        }
        if hidden > 0 {
            rows.push(Row::plain(Body::Blank));
            let text = if hidden == current.files.len() {
                "Nothing left to review in this Step. Space goes on to the next change.".into()
            } else {
                format!("{} hidden, already reviewed.", files(hidden))
            };
            rows.push(Row::plain(Body::Say(text, Tone::Quiet)));
        }
        rows
    }

    fn no_code(&self, step: &Step, rows: &mut Vec<Row>) {
        let mut say = |text: &str, tone| {
            rows.extend(wrap(text, self.width.min(76)).into_iter().map(|t| Row::plain(Body::Say(t, tone))))
        };
        if step.kind == StepKind::FromHere {
            say("You asked from BuildFrame", Tone::Quiet);
            say(&step.title, Tone::Title);
            say("", Tone::Text);
            if let Some(answer) = &step.answer {
                say("The agent answered", Tone::Quiet);
                answer.lines().for_each(|line| say(line, Tone::Text));
                say("", Tone::Text);
            }
        }
        say(
            if step.working {
                "The agent is working. No code has changed yet."
            } else {
                "No code changed in this Step."
            },
            Tone::Quiet,
        );
    }

    /// The Step at a glance: what was asked, how much changed, and where.
    fn opening(&self, step: usize, current: &Step, rows: &mut Vec<Row>) {
        let mut say = |text: &str, tone| {
            rows.extend(
                wrap(text, self.width.saturating_sub(3).min(90)).into_iter().map(|t| Row::plain(Body::Say(t, tone))),
            )
        };
        if self.title {
            say(&current.title, Tone::Title);
        }
        let (added, removed) = current.size();
        let commit = current.commit.as_ref().map(|c| format!("{} · {} · {}", c.short(), c.author, day(c.at)));
        let mut facts: Vec<String> = commit.into_iter().collect();
        facts.extend([
            files(current.files.len()),
            format!("+{added} −{removed}"),
            format!("{} left to review", self.session.left_in(step)),
        ]);
        for (who, words) in [
            ("shell", "during shell commands"),
            ("shared", "shared with another session"),
            ("unknown", "by an unknown author"),
        ] {
            let count = current.files.iter().filter(|f| f.author.short() == who).count();
            if count > 0 {
                facts.push(format!("{count} {words}"));
            }
        }
        say(&facts.join(" · "), Tone::Facts);
        if current.files.len() < 2 {
            return;
        }
        if self.roomy {
            rows.push(Row::plain(Body::Blank));
        }
        if current.by_folder() {
            rows.extend(current.folders().into_iter().map(|(name, list)| Row::plain(Body::Share(name, list, true))));
        } else {
            rows.extend(
                (0..current.files.len())
                    .map(|f| Row::plain(Body::Share(current.files[f].path.clone(), vec![f], false))),
            );
        }
    }

    fn file(&self, step: usize, file: usize, rows: &mut Vec<Row>) {
        let Some(current) = self.session.steps[step].files.get(file) else { return };
        if current.changes.is_empty() {
            let text = nothing_to_show(current).to_string();
            rows.push(Row {
                place: Some(Place::start(step, file)),
                other: None,
                starts: true,
                body: Body::Say(text, Tone::Quiet),
            });
            return;
        }
        for (index, change) in current.changes.iter().enumerate() {
            if index > 0 {
                rows.push(Row::plain(Body::Blank));
            }
            if !change.label.is_empty() {
                rows.push(Row::plain(Body::Label(change.label.clone())));
            }
            let language = crate::highlight::language(&current.path);
            let alone = change.lines.iter().all(|l| l.kind == change.lines[0].kind);
            let place = |line| Place { step, file, change: index, line };
            // A change that is all new would leave half of the screen empty.
            if self.split && !alone {
                for (old, new) in pairs(&change.lines) {
                    self.pair(change, (old, new), place, language, rows);
                }
            } else {
                for (at, line) in change.lines.iter().enumerate() {
                    for (n, code) in self.code(line, self.width, language).into_iter().enumerate() {
                        rows.push(Row { place: Some(place(at)), other: None, starts: n == 0, body: Body::Code(code) });
                    }
                    self.notes(place(at), rows);
                }
            }
        }
    }

    fn pair(
        &self,
        change: &Change,
        (old, new): (Option<usize>, Option<usize>),
        place: impl Fn(usize) -> Place,
        language: Language,
        rows: &mut Vec<Row>,
    ) {
        let half = |at: Option<usize>| at.map_or(vec![], |i| self.code(&change.lines[i], self.width / 2, language));
        let mut before = half(old);
        if let (Some(first), Some(at)) = (before.first_mut(), old) {
            first.number = Some(change.lines[at].old);
        }
        let (mut left, mut right) = (before.into_iter(), half(new).into_iter());
        let main = place(new.or(old).unwrap());
        let other = old.filter(|_| new.is_some() && old != new).map(&place);
        let mut starts = true;
        loop {
            let (l, r) = (left.next(), right.next());
            if l.is_none() && r.is_none() {
                break;
            }
            rows.push(Row { place: Some(main), other, starts, body: Body::Split(l, r) });
            starts = false;
        }
        if let Some(other) = other {
            self.notes(other, rows);
        }
        self.notes(main, rows);
    }

    fn code(&self, line: &Line, width: usize, language: Language) -> Vec<Code> {
        let classes = tokens(&line.text, language);
        let mut chars: Vec<char> = line.text.chars().collect();
        let room = width.saturating_sub(GUTTER + 1).max(12);
        let indent = chars.iter().take_while(|c| **c == ' ').count().min(room / 3);
        let mut parts = breaks(&chars, room, indent + 2);
        if !self.wrap && parts.len() > 1 {
            let end = parts[0].1 - 1;
            chars[end] = '…';
            parts = vec![(0, end + 1)];
        }
        let count = parts.len();
        let part = |(index, (from, to)): (usize, (usize, usize))| {
            let mut pieces: Vec<Piece> = Vec::new();
            if index > 0 {
                pieces.push(Piece { text: " ".repeat(indent + 2), token: Token::Plain, changed: false });
            }
            for (at, c) in chars.iter().enumerate().take(to).skip(from) {
                let token = classes.get(at).copied().unwrap_or(Token::Plain);
                let changed = line.changed.is_some_and(|(a, b)| (a..b).contains(&at));
                match pieces.last_mut() {
                    Some(last) if last.token == token && last.changed == changed => last.text.push(*c),
                    _ => pieces.push(Piece { text: c.to_string(), token, changed }),
                }
            }
            let (number, last) = ((index == 0).then_some(line.number), index + 1 == count);
            Code { kind: line.kind, number, pieces, from, count: to - from, last }
        };
        parts.into_iter().enumerate().map(part).collect()
    }

    fn notes(&self, place: Place, rows: &mut Vec<Row>) {
        if self.margin {
            return;
        }
        let notes = self.note(place, note_width(self.width));
        if notes.is_empty() {
            return;
        }
        let blank = self.roomy.then(|| (String::new(), Tone::Note));
        let all = blank.clone().into_iter().chain(notes).chain(blank);
        rows.extend(all.map(|(text, tone)| Row {
            place: Some(place),
            other: None,
            starts: false,
            body: Body::Note(text, tone),
        }));
    }

    /// A comment as wrapped lines, wherever it is drawn.
    pub fn note(&self, place: Place, width: usize) -> Vec<(String, Tone)> {
        let Some(comment) = self.session.comments.get(&place) else { return vec![] };
        let writing = self.writing.filter(|(at, _)| *at == place).map(|(_, rows)| rows);
        let state = if writing.is_some() {
            "✎ Your comment · saved as you type".to_string()
        } else {
            format!("{} Your comment · {}", comment.state.glyph(), comment.state.words())
        };
        let mut out = vec![(state, Tone::Note)];
        if let Some(rows) = writing {
            out.extend((0..rows).map(|row| (String::new(), Tone::Box(row))));
        } else {
            let lines = comment.text.split('\n').flat_map(|part| wrap(part, width));
            out.extend(lines.map(|t| (t, Tone::Text)));
        }
        if let Some(original) = &comment.original {
            out.extend(wrap(&format!("Code changed. It was: {original}"), width).into_iter().map(|t| (t, Tone::Quiet)));
        }
        if let Some(answer) = &comment.answer {
            out.push((String::new(), Tone::Text));
            out.push(("Agent".into(), Tone::Quiet));
            out.extend(answer.lines().flat_map(|l| wrap(l, width)).map(|t| (t, Tone::Text)));
        }
        out
    }
}

fn nothing_to_show(file: &FileChange) -> &'static str {
    match file.status {
        "binary" => "This is a binary file, so there is no code to show.",
        "renamed" => "It was only renamed.",
        "mode" => "Only its permissions changed.",
        "added" => "This new file is empty.",
        "deleted" => "This deleted file was empty.",
        _ => "There is no code to show.",
    }
}

/// Old and new lines that share a row, side by side.
fn pairs(lines: &[Line]) -> Vec<(Option<usize>, Option<usize>)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        if lines[at].kind == LineKind::Context {
            out.push((Some(at), Some(at)));
            at += 1;
            continue;
        }
        let run = |from: usize, kind| lines[from..].iter().take_while(|l| l.kind == kind).count();
        let removed = run(at, LineKind::Removed);
        let added = run(at + removed, LineKind::Added);
        for i in 0..removed.max(added) {
            out.push(((i < removed).then_some(at + i), (i < added).then_some(at + removed + i)));
        }
        at += removed + added;
    }
    out
}
