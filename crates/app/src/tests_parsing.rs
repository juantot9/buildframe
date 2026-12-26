//! The colours of code (`parsing.rs`).

use crate::highlight::Token::{self, *};
use crate::parsing::colours;
use buildframe_core::{Change, Line, LineKind};

pub fn change(lines: &[(char, &str)]) -> Change {
    let line = |(at, (sign, text)): (usize, &(char, &str))| Line {
        kind: match sign {
            '+' => LineKind::Added,
            '-' => LineKind::Removed,
            _ => LineKind::Context,
        },
        number: at + 1,
        old: at + 1,
        text: text.to_string(),
        tabs: vec![],
        changed: None,
    };
    Change { label: String::new(), lines: lines.iter().enumerate().map(line).collect() }
}

/// The token a word starts with, and that every character of a line has one.
pub fn at(path: &str, change: &Change, line: usize, word: &str) -> Token {
    let colours = colours(path, change);
    let text = &change.lines[line].text;
    assert_eq!(colours[line].len(), text.chars().count());
    colours[line][text[..text.find(word).unwrap()].chars().count()]
}

#[test]
fn a_piece_from_the_middle_of_a_file_is_understood() {
    let ts = change(&[
        (' ', "    return notFound(`é ${id}`);"),
        (' ', "  }"),
        ('+', "  async list(req: Request): Promise<Response> {"),
        ('+', "    const all = this.users.filter((u) => u.active); // why"),
    ]);
    let found = [(0, "return"), (0, "notFound"), (0, "é"), (0, "id"), (2, "Request"), (3, "this"), (3, "filter")];
    let found = found.map(|(line, word)| at("a.ts", &ts, line, word));
    assert_eq!(found, [Keyword, Call, Text, Plain, Type, Keyword, Call]);
    assert_eq!(at("a.ts", &ts, 3, "// why"), Remark);
    let rust = change(&[('+', "    pub fn new<'a>(name: &'a str) -> Option<Self> {"), ('+', "        vec![1]")]);
    assert_eq!(
        [at("a.rs", &rust, 0, "fn"), at("a.rs", &rust, 0, "Option"), at("a.rs", &rust, 1, "1")],
        [Keyword, Type, Number]
    );
}

#[test]
fn each_side_is_read_as_it_was() {
    // The comment opened by the new side must not swallow the old one.
    let both = change(&[
        ('-', "let before = 1;"),
        ('+', "/* let after = 1;"),
        ('+', "let hidden = 2; */"),
        (' ', "let shown = 3;"),
    ]);
    let words = [(0, "let"), (1, "let"), (2, "hidden"), (3, "let")];
    assert_eq!(words.map(|(line, word)| at("a.js", &both, line, word)), [Keyword, Remark, Remark, Keyword]);
}

#[test]
fn languages_without_a_grammar_keep_the_small_lexer() {
    let ruby = change(&[('+', "def go() # why")]);
    assert_eq!([at("a.rb", &ruby, 0, "def"), at("a.rb", &ruby, 0, "why")], [Keyword, Remark]);
}

#[test]
fn a_very_long_change_is_not_parsed() {
    let line = "const a: Thing = 1;";
    let long = change(&vec![('+', line); 12_000]);
    assert_eq!(at("a.ts", &long, 0, "Thing"), Plain);
    assert_eq!(at("a.ts", &long, 11_999, "const"), Keyword);
}
