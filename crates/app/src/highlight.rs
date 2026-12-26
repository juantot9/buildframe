//! A small lexer, for the languages without a grammar (`parsing.rs`).

use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Token {
    Plain,
    Keyword,
    Text,
    Number,
    Remark,
    Call,
    Type,
}

/// How a family of languages is written. A small lexer, not a parser.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    Braces,
    Rust,
    Hash,
    Sql,
    Prose,
}

pub fn language(path: &str) -> Language {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rsplit_once('.').map_or(name, |(_, end)| end).to_ascii_lowercase().as_str() {
        "rs" => Language::Rust,
        "py" | "rb" | "sh" | "bash" | "zsh" | "fish" | "yml" | "yaml" | "toml" | "makefile" | "dockerfile" | "ex"
        | "exs" | "gd" | "r" => Language::Hash,
        "sql" => Language::Sql,
        "md" | "txt" | "rst" | "csv" | "lock" | "license" | "gitignore" => Language::Prose,
        _ => Language::Braces,
    }
}

const BRACES: &str = " abstract any as async await bool boolean break case catch char class const constructor continue default defer delete do \
double else enum export extends extern false final finally float for from func function go goto if implements import in instanceof int interface \
internal is let long map match namespace new nil null number object of operator out override package private protected public range readonly \
return satisfies sealed select short sizeof static string struct super switch template this throw throws true try type typedef typeof \
undefined union unsigned using val var virtual void volatile when where while with yield ";
const RUST: &str = " as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref \
return self Self static struct super trait true type unsafe use where while ";
const HASH: &str = " and as assert async await begin break case class const continue def defmodule del do done elif else elsif end ensure esac \
except extends export false False fi finally fn for from func function global if import in is lambda let local match module nil None nonlocal not \
null onready or pass raise require rescue return self signal static super then true True try until var when while with yield ";
const SQL: &str = " add all alter and as asc begin between by case check column commit constraint create default delete desc distinct drop else \
end exists foreign from group having in index inner insert into is join key left like limit not null on or order outer primary references \
right rollback select set table then transaction union unique update using values view when where with ";

/// Looked up for every word on the page, so the lists are split only once.
fn keywords(language: Language, list: &'static str) -> &'static HashSet<&'static str> {
    static SETS: [OnceLock<HashSet<&'static str>>; 5] = [const { OnceLock::new() }; 5];
    SETS[language as usize].get_or_init(|| list.split_whitespace().collect())
}

/// One token per character.
pub fn tokens(line: &str, language: Language) -> Vec<Token> {
    let chars: Vec<char> = line.chars().collect();
    if language == Language::Prose {
        let heading = line.starts_with('#');
        return vec![if heading { Token::Keyword } else { Token::Plain }; chars.len()];
    }
    let trimmed = line.trim_start();
    let whole = match language {
        Language::Hash => trimmed.starts_with('#'),
        Language::Sql => trimmed.starts_with("--"),
        // Inside a block comment, each line usually starts with a star.
        _ => ["//", "/*", "* ", "*/"].iter().any(|m| trimmed.starts_with(m)) || trimmed == "*",
    };
    if whole {
        return vec![Token::Remark; chars.len()];
    }
    let (list, remark): (&'static str, &[char]) = match language {
        Language::Rust => (RUST, &['/', '/']),
        Language::Hash => (HASH, &['#']),
        Language::Sql => (SQL, &['-', '-']),
        _ => (BRACES, &['/', '/']),
    };
    let words = keywords(language, list);
    let mut out = Vec::with_capacity(chars.len());
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let start = at;
        // A Rust lifetime starts like a character but never closes nearby.
        let lifetime = language == Language::Rust && c == '\'' && !chars[at + 1..].iter().take(4).any(|c| *c == '\'');
        let token = if chars[at..].starts_with(remark) && (at == 0 || chars[at - 1] == ' ') {
            at = chars.len();
            Token::Remark
        } else if matches!(c, '\'' | '"' | '`') && !lifetime {
            at += 1;
            while at < chars.len() && chars[at] != c {
                at += if chars[at] == '\\' { 2 } else { 1 };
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
            // No keyword is longer than this, and most names are. Every keyword is ASCII, so the word is
            // spelled on the stack rather than in a new string for each name on the page.
            let known = at - start <= 12 && chars[start..at].iter().all(char::is_ascii) && {
                let mut word = [0u8; 12];
                for (slot, c) in word.iter_mut().zip(&chars[start..at]) {
                    *slot = if language == Language::Sql { c.to_ascii_lowercase() } else { *c } as u8;
                }
                std::str::from_utf8(&word[..at - start]).is_ok_and(|word| words.contains(word))
            };
            if known {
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
