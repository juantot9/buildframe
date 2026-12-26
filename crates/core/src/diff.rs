//! Reads Git's diff into files, changes and lines.

use crate::model::{Author, Change, FileChange, Line, LineKind};
use crate::words;

/// `"a\303\251.txt"` and friends: Git quotes a path that holds a quote, a backslash or a control character.
fn unquote(path: &str) -> String {
    let Some(inner) = path.strip_prefix('"').and_then(|p| p.strip_suffix('"')) else {
        return path.into();
    };
    let mut out = Vec::new();
    let mut bytes = inner.bytes().peekable();
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            out.push(byte);
            continue;
        }
        match bytes.next() {
            Some(b'n') => out.push(b'\n'),
            Some(b't') => out.push(b'\t'),
            Some(b'r') => out.push(b'\r'),
            Some(digit @ b'0'..=b'7') => {
                let mut value = u32::from(digit - b'0');
                for _ in 0..2 {
                    if let Some(next) = bytes.next_if(|b| (b'0'..=b'7').contains(b)) {
                        value = value * 8 + u32::from(next - b'0');
                    }
                }
                out.push(value as u8);
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn side(path: &str) -> String {
    let path = unquote(path.trim_end_matches('\t'));
    path.strip_prefix("a/").or_else(|| path.strip_prefix("b/")).map(String::from).unwrap_or(path)
}

/// `diff --git a/x b/x`: needed only when no other line names the file.
fn both(head: &str) -> String {
    if head.ends_with('"') {
        return head.rfind(" \"").map_or_else(String::new, |at| side(&head[at + 1..]));
    }
    // Both halves are the same path here, so the middle is where they meet.
    let half = head.len() / 2;
    head.get(half + 1..).map_or_else(String::new, side)
}

fn numbers(head: &str) -> Option<(usize, usize, &str)> {
    let rest = head.strip_prefix("@@ -")?;
    let (range, label) = rest.split_once(" @@")?;
    let (old, new) = range.split_once(" +")?;
    let first = |s: &str| s.split(',').next()?.parse().ok();
    Some((first(old)?, first(new)?, label.trim()))
}

pub fn parse(text: &str) -> Vec<FileChange> {
    let mut files: Vec<FileChange> = Vec::new();
    let (mut old, mut new) = (0, 0);
    // Inside a change, what a line means depends on its first character only.
    let mut inside = false;
    for raw in text.split_terminator('\n') {
        if let Some(head) = raw.strip_prefix("diff --git ") {
            inside = false;
            files.push(FileChange {
                path: both(head),
                status: "modified",
                renamed_from: None,
                author: Author::Unknown,
                content: String::new(),
                changes: vec![],
            });
            continue;
        }
        let Some(file) = files.last_mut() else { continue };
        if let Some((from, to, label)) = numbers(raw).filter(|_| !inside || raw.starts_with("@@ -")) {
            inside = true;
            (old, new) = (from, to);
            let label = match file.status {
                "added" => "new file",
                "deleted" => "deleted file",
                _ => label,
            };
            file.changes.push(Change { label: label.into(), lines: vec![] });
            continue;
        }
        if inside {
            let (kind, number) = match raw.as_bytes().first() {
                Some(b'+') => (LineKind::Added, new),
                Some(b'-') => (LineKind::Removed, old),
                Some(b' ') | None => (LineKind::Context, new),
                // "\ No newline at end of file"
                _ => continue,
            };
            let before = old;
            old += (kind != LineKind::Added) as usize;
            new += (kind != LineKind::Removed) as usize;
            let source = raw.get(1..).unwrap_or("").trim_end_matches('\r');
            let tabs = source.chars().enumerate().filter(|(_, c)| *c == '\t').enumerate();
            let tabs = tabs.map(|(before, (at, _))| at + before * (crate::TAB.len() - 1)).collect();
            let text = source.replace('\t', crate::TAB);
            let line = Line { kind, number, old: before, text, tabs, changed: None };
            file.changes.last_mut().expect("a change has begun").lines.push(line);
        } else if let Some(path) = raw.strip_prefix("--- ").or_else(|| raw.strip_prefix("+++ ")) {
            if path != "/dev/null" {
                file.path = side(path);
            }
        } else if raw.starts_with("new file") {
            file.status = "added";
        } else if raw.starts_with("deleted file") {
            file.status = "deleted";
        } else if raw.starts_with("old mode") {
            file.status = "mode";
        } else if let Some(path) = raw.strip_prefix("rename from ") {
            file.renamed_from = Some(unquote(path));
            file.status = "renamed";
        } else if let Some(path) = raw.strip_prefix("rename to ") {
            file.path = unquote(path);
        } else if let Some(names) = raw.strip_prefix("index ") {
            file.content = names.split(' ').next().unwrap_or("").into();
        } else if raw.starts_with("Binary files ") {
            file.status = "binary";
        }
    }
    for change in files.iter_mut().flat_map(|f| &mut f.changes) {
        mark_words(&mut change.lines);
    }
    files
}

/// Pairs each run of removed lines with the added run right after it.
fn mark_words(lines: &mut [Line]) {
    let mut at = 0;
    while at < lines.len() {
        let run = |from: usize, kind| lines[from..].iter().take_while(|l| l.kind == kind).count();
        let removed = run(at, LineKind::Removed);
        let added = run(at + removed, LineKind::Added);
        for pair in 0..removed.min(added) {
            let (a, b) = (at + pair, at + removed + pair);
            if let Some((left, right)) = words::changed(&lines[a].text, &lines[b].text) {
                lines[a].changed = Some(left);
                lines[b].changed = Some(right);
            }
        }
        at += (removed + added).max(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_are_shown_as_spaces_and_given_back() {
        let files = parse("diff --git a/a.go b/a.go\n--- a/a.go\n+++ b/a.go\n@@ -1 +1 @@\n+\tif é {\t// \tx\n");
        let line = &files[0].changes[0].lines[0];
        assert_eq!(line.text, "    if é {    //     x");
        assert_eq!(line.source(0, usize::MAX), "\tif é {\t// \tx");
        assert_eq!(line.source(4, 6), "if");
        assert_eq!(line.source(2, 6), "  if");
    }

    #[test]
    fn reads_every_kind_of_file() {
        let text = "\
diff --git a/src/a b.ts b/src/a b.ts\nindex 11..22 100644\n--- a/src/a b.ts\t\n+++ b/src/a b.ts\t\n@@ -3,3 +3,4 @@ fn x()\n one\n-two\n+two!\n+--- three\n four\n\\ No newline at end of file
diff --git a/old.ts b/new.ts\nsimilarity index 100%\nrename from old.ts\nrename to new.ts
diff --git a/p.png b/p.png\nnew file mode 100644\nindex 00..33\nBinary files /dev/null and b/p.png differ
diff --git a/run.sh b/run.sh\nold mode 100644\nnew mode 100755
diff --git \"a/q\\\"\\303\\251\" \"b/q\\\"\\303\\251\"\ndeleted file mode 100644\nindex 44..00\n--- \"a/q\\\"\\303\\251\"\n+++ /dev/null\n@@ -1 +0,0 @@\n-gone\n";
        let files = parse(text);
        let seen: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.status, f.size())).collect();
        assert_eq!(
            seen,
            [
                ("src/a b.ts", "modified", (2, 1)),
                ("new.ts", "renamed", (0, 0)),
                ("p.png", "binary", (0, 0)),
                ("run.sh", "mode", (0, 0)),
                ("q\"é", "deleted", (0, 1))
            ]
        );
        let lines = &files[0].changes[0].lines;
        assert_eq!(files[0].changes[0].label, "fn x()");
        assert_eq!(lines[1].changed, Some((3, 3)));
        assert_eq!(lines[2].changed, Some((3, 4)));
        // A changed line that looks like a header is still a line.
        assert_eq!((lines[3].text.as_str(), lines[3].number), ("--- three", 5));
        assert_eq!((lines[4].number, lines[4].old), (6, 5));
        assert_eq!(files[1].renamed_from.as_deref(), Some("old.ts"));
    }
}
