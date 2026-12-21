//! Small stand-ins for a real highlighter and word diff.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Token {
    Plain,
    Keyword,
    Text,
    Number,
    Remark,
    Call,
}

const KEYWORDS: &[&str] = &[
    "async", "await", "class", "const", "constructor", "else", "export", "extends", "false", "from", "function", "if",
    "import", "interface", "let", "new", "null", "private", "readonly", "return", "this", "throw", "true", "try",
    "catch", "undefined",
];

/// One token per character.
pub fn tokens(line: &str) -> Vec<Token> {
    let chars: Vec<char> = line.chars().collect();
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with("* ") || trimmed.starts_with("*/") {
        return vec![Token::Remark; chars.len()];
    }
    let mut out = Vec::with_capacity(chars.len());
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let start = at;
        let token = if matches!(c, '\'' | '"' | '`') {
            at += 1;
            while at < chars.len() && chars[at] != c {
                at += 1;
            }
            at = (at + 1).min(chars.len());
            Token::Text
        } else if c.is_ascii_digit() {
            while at < chars.len() && (chars[at].is_ascii_digit() || matches!(chars[at], '_' | '.')) {
                at += 1;
            }
            Token::Number
        } else if c.is_alphabetic() || c == '_' {
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            let word: String = chars[start..at].iter().collect();
            if KEYWORDS.contains(&word.as_str()) {
                Token::Keyword
            } else if chars.get(at) == Some(&'(') {
                Token::Call
            } else {
                Token::Plain
            }
        } else {
            at += 1;
            Token::Plain
        };
        out.extend(std::iter::repeat_n(token, at - start));
    }
    out
}

fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in text.chars() {
        let joins = c.is_alphanumeric() && out.last().and_then(|w| w.chars().last()).is_some_and(char::is_alphanumeric);
        if joins {
            out.last_mut().unwrap().push(c);
        } else {
            out.push(c.to_string());
        }
    }
    out
}

type Range = (usize, usize);

/// The differing middle of two lines, in characters. None when little is shared.
pub fn changed_range(old: &str, new: &str) -> Option<(Range, Range)> {
    let (a, b) = (words(old), words(new));
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let most = a.len().min(b.len()) - head;
    let tail = a.iter().rev().zip(b.iter().rev()).take(most).take_while(|(x, y)| x == y).count();
    let length = |w: &[String]| w.iter().map(|x| x.chars().count()).sum::<usize>();
    let start = length(&a[..head]);
    let (end_a, end_b) = (start + length(&a[head..a.len() - tail]), start + length(&b[head..b.len() - tail]));
    let shared = old.trim().chars().count().max(1);
    let same = shared.saturating_sub(end_a - start);
    (same * 3 >= shared).then_some(((start, end_a), (start, end_b)))
}
