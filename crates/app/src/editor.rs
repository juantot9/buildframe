//! Opens a line in the user's editor.

use std::path::Path;
use std::process::Command;

/// The words after the editor's name that open this line.
fn arguments(editor: &str, file: &str, line: usize) -> Vec<String> {
    let name = editor.rsplit(['/', '\\']).next().unwrap_or(editor).trim_end_matches(".exe").trim_end_matches(".cmd");
    match name {
        "code" | "code-insiders" | "cursor" | "windsurf" | "codium" => vec!["-g".into(), format!("{file}:{line}")],
        "hx" | "helix" | "zed" | "subl" => vec![format!("{file}:{line}")],
        "vi" | "vim" | "nvim" | "nano" | "emacs" | "emacsclient" | "kak" | "micro" => {
            vec![format!("+{line}"), file.into()]
        }
        _ => vec![file.into()],
    }
}

pub fn open(path: &Path, line: usize) -> Result<(), String> {
    if !path.exists() {
        return Err("This file is not there any more.".into());
    }
    let named = ["VISUAL", "EDITOR"].iter().find_map(|v| std::env::var(v).ok().filter(|v| !v.trim().is_empty()));
    let whole = named.unwrap_or_else(|| if cfg!(windows) { "notepad.exe" } else { "vi" }.into());
    // `code --wait` and the like: a program and its own arguments.
    let mut words = whole.split_whitespace();
    let editor = words.next().unwrap_or_default();
    let status = Command::new(editor).args(words).args(arguments(editor, &path.to_string_lossy(), line)).status();
    match status {
        Ok(_) => Ok(()),
        Err(why) => Err(format!("{editor} could not start: {why}. Set EDITOR to the one you use.")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn each_editor_gets_the_line_its_own_way() {
        assert_eq!(super::arguments("/usr/bin/nvim", "a.ts", 7), ["+7", "a.ts"]);
        assert_eq!(super::arguments("code", "a.ts", 7), ["-g", "a.ts:7"]);
        assert_eq!(super::arguments("other", "a.ts", 7), ["a.ts"]);
    }
}
