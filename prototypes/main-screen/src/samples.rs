//! Builds the made-up session from the .diff samples, plus one generated huge Step.

use crate::highlight::changed_range;
use crate::model::*;

fn parse(text: &str) -> Vec<FileChange> {
    let mut files: Vec<FileChange> = Vec::new();
    let (mut old, mut new) = (0, 0);
    for raw in text.lines() {
        if let Some(head) = raw.strip_prefix("=== ") {
            let parts: Vec<&str> = head.split('|').collect();
            let author = match parts[2] {
                "agent" => Author::Agent,
                "you" => Author::You,
                "unknown" => Author::Unknown,
                shell => Author::Shell(shell.trim_start_matches("shell: ").into()),
            };
            files.push(FileChange {
                path: parts[0].into(),
                status: parts[1].into(),
                author,
                renamed_from: parts.get(3).map(|p| p.to_string()),
                changes: vec![],
            });
        } else if let Some(head) = raw.strip_prefix("@@ ") {
            let mut parts = head.splitn(3, ' ');
            old = parts.next().unwrap().parse().unwrap();
            new = parts.next().unwrap().parse().unwrap();
            let label = parts.next().unwrap_or("").to_string();
            files.last_mut().unwrap().changes.push(Change { label, lines: vec![] });
        } else {
            let (kind, number) = match raw.as_bytes().first() {
                Some(b'+') => (LineKind::Added, new),
                Some(b'-') => (LineKind::Removed, old),
                _ => (LineKind::Context, new),
            };
            let before = old;
            if kind != LineKind::Added {
                old += 1;
            }
            if kind != LineKind::Removed {
                new += 1;
            }
            let text = raw.get(1..).unwrap_or("").to_string();
            let change = files.last_mut().unwrap().changes.last_mut().unwrap();
            change.lines.push(Line { kind, number, old: before, text, changed: None });
        }
    }
    for change in files.iter_mut().flat_map(|f| &mut f.changes) {
        mark_changed_words(&mut change.lines);
    }
    files
}

/// Pairs each run of removed lines with the added run right after it.
fn mark_changed_words(lines: &mut [Line]) {
    let mut at = 0;
    while at < lines.len() {
        let run = |from: usize, kind| lines[from..].iter().take_while(|l| l.kind == kind).count();
        let removed = run(at, LineKind::Removed);
        let added = run(at + removed, LineKind::Added);
        for pair in 0..removed.min(added) {
            let (a, b) = (at + pair, at + removed + pair);
            if let Some((left, right)) = changed_range(&lines[a].text, &lines[b].text) {
                lines[a].changed = Some(left);
                lines[b].changed = Some(right);
            }
        }
        at += (removed + added).max(1);
    }
}

fn huge() -> Vec<FileChange> {
    let areas = ["accounts", "billing", "catalog", "orders", "search", "shipping"];
    let nouns = ["list", "create", "update", "remove", "export", "import", "archive", "restore", "merge", "audit"];
    let mut text = String::new();
    for area in areas {
        for noun in nouns {
            text += &format!("=== src/handlers/{area}/{noun}.ts|modified|agent\n@@ 1 1 imports\n");
            text += " import { database } from '../../database';\n";
            text += "-import { HttpError } from '../../errors';\n+import { Failure, toResponse } from '../../failure';\n \n";
            for part in 0..4 {
                let line = 20 + part * 40;
                text += &format!("@@ {line} {line} {noun}{part}\n");
                text += &format!(" export async function {noun}{part}(input: {area}Input) {{\n");
                text += &format!("   const rows = await database.{area}.{noun}(input);\n");
                text += &format!("-  if (rows.length === 0) throw new HttpError(404, '{area} not found');\n");
                text += &format!("+  if (rows.length === 0) return toResponse(Failure.notFound('{area}'));\n");
                text += "-  try {\n-    return await publish(rows);\n-  } catch (error) {\n-    throw new HttpError(500, String(error));\n-  }\n";
                text += "+  const published = await publish(rows);\n+  if (!published.ok) return toResponse(published.failure);\n+  return published.value;\n }\n";
            }
        }
    }
    parse(&text)
}

fn step(title: &str, time: &str, files: Vec<FileChange>) -> Step {
    Step { title: title.into(), time: time.into(), files, answer: None, working: false }
}

/// The Step the prototype opens on: the latest finished one.
pub const LATEST: usize = 5;

pub fn session() -> Session {
    let mut session = Session {
        steps: vec![
            step("Fix the login redirect, it loses the page I came from", "14:02", parse(include_str!("../samples/login.diff"))),
            step("Your edits", "14:09", parse(include_str!("../samples/yours.diff"))),
            step("Move every handler to the new Failure type", "14:15", huge()),
            step("Why does publish retry twice?", "14:41", vec![]),
            step("Outside this session", "15:20", parse(include_str!("../samples/outside.diff"))),
            step("Add rate limiting to the API, 60 requests a minute per user", "15:24", parse(include_str!("../samples/limits.diff"))),
        ],
        ..Default::default()
    };
    session.steps[3].answer = Some(
        "The queue client retries once on its own, and publish() retries once more around it. \
         The outer retry was added before the client had one, so it can go. No code was changed."
            .into(),
    );
    session.reviewed.extend([(0, 0), (0, 1), (1, 0), (5, 2)]);
    session.reopened.insert((5, 1));
    let at = |file, change, line| Place { step: LATEST, file, change, line };
    let comment = |text: &str, state, answer: Option<&str>, original: Option<&str>| Comment {
        text: text.into(),
        state,
        answer: answer.map(Into::into),
        original: original.map(Into::into),
    };
    session.comments.insert(
        at(0, 0, 17),
        comment("Old callers are never removed. Does this map grow forever?", CommentState::NotSent, None, None),
    );
    session.comments.insert(
        at(1, 1, 6),
        comment(
            "Limit by user, not by address.",
            CommentState::Done,
            Some("It now uses session.userId. Requests without a session never reach this line."),
            Some("limiter.take(request.ip)"),
        ),
    );
    session.comments.insert(
        at(4, 0, 2),
        comment("Is this package still maintained?", CommentState::Failed, None, None),
    );
    session.comments.insert(
        at(6, 0, 2),
        comment("I did not ask for this. Why 60?", CommentState::Unknown, None, None),
    );
    session
}

/// What the agent adds, one change at a time, in the "agent working" sample.
pub fn live_files() -> Vec<FileChange> {
    let mut files = parse(include_str!("../samples/login.diff"));
    files.extend(parse(include_str!("../samples/yours.diff")));
    for file in &mut files {
        file.author = Author::Agent;
        file.path = file.path.replace("login", "logout");
    }
    files[2].path = "src/auth/paths.ts".into();
    files
}
