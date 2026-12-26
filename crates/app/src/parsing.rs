//! The colours of a change. Tree-sitter reads the languages with a grammar (OpenTUI's own, and grammars.rs); the
//! small lexer in highlight.rs reads the others. Each side of a change is read whole, so a string or a comment may span lines.
//! What was read is kept: rows are laid out again at every key, and reading costs far more than laying out.

use crate::highlight::{Token, language, tokens};
use buildframe_core::{Change, LineKind, Session, StepKind};
use opentui::syntax::{Capture, filetype_for_path, has_grammar, highlights};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};

/// For each line, one token per character.
pub type Colours = Arc<Vec<Vec<Token>>>;

/// Bytes on one side. Nobody reads more than this, and it would hold the screen for a fifth of a second.
const TOO_LONG: usize = 200_000;
/// Changes kept, before starting over.
const KEPT: usize = 4_000;

static READ: Mutex<Option<HashMap<u64, Colours>>> = Mutex::new(None);

/// Grammars name what they find: `function.method`, `string.escape`. The start of the name says enough.
fn token(name: &str, filetype: &str) -> Token {
    match name {
        // Lua's rules call the braces of a table that.
        "constructor" if filetype == "lua" => return Token::Plain,
        // The keys, which JSON calls by the name below.
        "property" if matches!(filetype, "css" | "toml" | "yaml") => return Token::Call,
        "variable.builtin" => return Token::Keyword,
        "string.special.key" => return Token::Call,
        _ => {}
    }
    match name.split('.').next().unwrap_or(name) {
        "keyword" | "conditional" | "repeat" | "preproc" => Token::Keyword,
        "string" | "escape" | "character" => Token::Text,
        "number" | "boolean" | "constant" | "float" => Token::Number,
        "function" | "method" => Token::Call,
        "type" | "constructor" | "tag" | "module" => Token::Type,
        "comment" => Token::Remark,
        // Markdown.
        "text" if name == "text.title" => Token::Keyword,
        "text" if name == "text.literal" => Token::Text,
        "text" if name == "text.uri" || name == "text.reference" => Token::Call,
        _ => Token::Plain,
    }
}

/// One side of a change, as one text. The tokens of its lines go to `out`.
fn side(change: &Change, without: LineKind, filetype: &str, out: &mut [Vec<Token>]) -> Option<()> {
    let lines = || change.lines.iter().enumerate().filter(|(_, l)| l.kind != without);
    let text: String = lines().flat_map(|(_, l)| [l.text.as_str(), "\n"]).collect();
    if text.len() > TOO_LONG {
        return None;
    }
    // Enclosing pieces come first, so the ones inside them are laid over.
    let mut bytes = vec![Token::Plain; text.len()];
    for Capture { start, end, name } in highlights(&text, filetype)? {
        bytes[start..end].fill(token(name, filetype));
    }
    let mut at = 0;
    for (index, line) in lines() {
        out[index] = line.text.char_indices().map(|(byte, _)| bytes[at + byte]).collect();
        at += line.text.len() + 1;
    }
    Some(())
}

fn read(path: &str, change: &Change) -> Vec<Vec<Token>> {
    let mut out = vec![vec![]; change.lines.len()];
    let has = |kind| change.lines.iter().any(|l| l.kind == kind);
    crate::grammars::register();
    let parsed = filetype_for_path(path).filter(|f| has_grammar(f)).and_then(|filetype| {
        if has(LineKind::Removed) {
            side(change, LineKind::Added, filetype, &mut out)?;
        }
        // Second, so lines on both sides wear the colours of the new one.
        if has(LineKind::Added) || !has(LineKind::Removed) {
            side(change, LineKind::Removed, filetype, &mut out)?;
        }
        Some(())
    });
    if parsed.is_none() {
        let language = language(path);
        out = change.lines.iter().map(|l| tokens(&l.text, language)).collect();
    }
    out
}

pub fn colours(path: &str, change: &Change) -> Colours {
    let mut hasher = DefaultHasher::new();
    path.rsplit('/').next().hash(&mut hasher);
    for line in &change.lines {
        (line.kind as u8, &line.text).hash(&mut hasher);
    }
    let key = hasher.finish();
    let kept = || READ.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = kept().as_ref().and_then(|all| all.get(&key)) {
        return known.clone();
    }
    // Read with the lock open: the worker and the screen may both be reading.
    let new = Arc::new(read(path, change));
    let mut kept = kept();
    let all = kept.get_or_insert_default();
    if all.len() >= KEPT {
        all.clear();
    }
    all.insert(key, new.clone());
    new
}

/// Reads the Steps likely to be shown first, on the worker's thread, so the screen does not wait for them.
pub fn prepare(session: &Session) {
    let full = || session.steps.iter().filter(|s| !s.files.is_empty());
    // Commits open on the first one. A session opens on the last finished Step, and one more may be in progress.
    let commits = session.steps.first().is_some_and(|s| s.kind == StepKind::Commit);
    let likely: Vec<_> = if commits { full().take(1).collect() } else { full().rev().take(2).collect() };
    for file in likely.into_iter().flat_map(|s| &s.files) {
        for change in &file.changes {
            colours(&file.path, change);
        }
    }
}
