//! The exact text a message carries to the agent.

pub struct Part {
    pub text: String,
    pub path: String,
    pub line: usize,
    pub old_side: bool,
    pub quote: String,
}

/// Each comment, then where it is and the code it is about. Nothing else is added.
pub fn message(parts: &[Part]) -> String {
    let one = |p: &Part| {
        let side = if p.old_side { " (removed line)" } else { "" };
        let quote = if p.quote.trim().is_empty() { String::new() } else { format!("\n> {}", p.quote) };
        format!("{}\n\n{}:{}{side}{quote}", p.text.trim(), p.path, p.line)
    };
    parts.iter().map(one).collect::<Vec<_>>().join("\n\n---\n\n")
}

/// What the Step it starts is called.
pub fn title(texts: &[String]) -> String {
    let first = texts.first().map_or("", |t| t.trim()).replace('\n', " ");
    if texts.len() > 1 { format!("{first} (and {} more)", texts.len() - 1) } else { first }
}
