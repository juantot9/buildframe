//! Opens a line in the user's editor.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The words after the editor's name that open this line.
fn arguments(editor: &str, file: &str, line: usize) -> Vec<String> {
    let name = editor.rsplit(['/', '\\']).next().unwrap_or(editor).to_lowercase();
    match name.trim_end_matches(".exe").trim_end_matches(".cmd") {
        "code" | "code-insiders" | "cursor" | "windsurf" | "codium" => vec!["-g".into(), format!("{file}:{line}")],
        "hx" | "helix" | "zed" | "subl" => vec![format!("{file}:{line}")],
        "vi" | "vim" | "nvim" | "nano" | "emacs" | "emacsclient" | "kak" | "micro" => {
            vec![format!("+{line}"), file.into()]
        }
        _ => vec![file.into()],
    }
}

/// `code --wait` and the like: a program and its own arguments. Quotes keep a path with spaces in one piece, and a
/// path to a program that is there needs none.
fn words(whole: &str) -> Vec<String> {
    if Path::new(whole).is_file() {
        return vec![whole.into()];
    }
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in whole.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => out.push(String::new()),
            c => out.last_mut().expect("starts with one").push(c),
        }
    }
    out.retain(|word| !word.is_empty());
    out
}

/// The file to start. Windows itself only looks for `.exe`, but `code` and others are `.cmd` files there.
fn program(editor: &str, folders: &[PathBuf]) -> PathBuf {
    let ends = |end: &&str| editor.to_lowercase().ends_with(*end);
    let endings = [".exe", ".cmd", ".bat", ".com"];
    if !cfg!(windows) || endings.iter().any(&ends) && editor.contains(['/', '\\']) {
        return editor.into();
    }
    let endings = if endings.iter().any(ends) { &[""][..] } else { &endings[..] };
    // A path joined to a folder stays itself when it is a full one.
    let mut files = folders.iter().flat_map(|f| endings.iter().map(move |end| f.join(format!("{editor}{end}"))));
    files.find(|file| file.is_file()).unwrap_or_else(|| editor.into())
}

pub fn open(path: &Path, line: usize) -> Result<(), String> {
    if !path.exists() {
        return Err("This file is not there any more.".into());
    }
    let named = ["VISUAL", "EDITOR"].iter().find_map(|v| std::env::var(v).ok().filter(|v| !v.trim().is_empty()));
    let whole = named.unwrap_or_else(|| if cfg!(windows) { "notepad.exe" } else { "vi" }.into());
    let words = words(whole.trim());
    let Some((editor, own)) = words.split_first() else { return Err("Set EDITOR to the one you use.".into()) };
    let folders: Vec<PathBuf> = std::env::var_os("PATH").iter().flat_map(std::env::split_paths).collect();
    let mut command = Command::new(program(editor, &folders));
    let status = command.args(own).args(arguments(editor, &path.to_string_lossy(), line)).status();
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
        assert_eq!(super::arguments("C:\\Apps\\Code.exe", "a.ts", 7), ["-g", "a.ts:7"]);
    }

    #[test]
    fn an_editor_can_have_spaces_and_arguments() {
        assert_eq!(super::words("code --wait"), ["code", "--wait"]);
        assert_eq!(super::words("\"C:\\My Apps\\code.cmd\" --wait"), ["C:\\My Apps\\code.cmd", "--wait"]);
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("my editor.exe");
        std::fs::write(&file, "").unwrap();
        assert_eq!(super::words(file.to_str().unwrap()), [file.to_str().unwrap()]);
    }

    #[cfg(windows)]
    #[test]
    fn windows_finds_editors_that_are_scripts() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("code.cmd");
        // VS Code has both: the first is for other systems and cannot be started here.
        std::fs::write(dir.path().join("code"), "").unwrap();
        std::fs::write(&script, "").unwrap();
        let folders = [dir.path().to_path_buf()];
        assert_eq!(super::program("code", &folders), script);
        assert_eq!(super::program("code.cmd", &folders), script);
        assert_eq!(super::program(dir.path().join("code").to_str().unwrap(), &folders), script);
        assert_eq!(super::program("missing", &folders), std::path::Path::new("missing"));
    }
}
