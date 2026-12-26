//! For tests: builds a made-up session from the .diff samples, plus one generated huge Step.

use buildframe_core::*;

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
                status: ["added", "deleted", "renamed", "binary"]
                    .into_iter()
                    .find(|s| *s == parts[1])
                    .unwrap_or("modified"),
                content: parts[0].into(),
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
            change.lines.push(Line { kind, number, old: before, text, tabs: vec![], changed: None });
        }
    }
    files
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

fn step(id: i64, title: &str, files: Vec<FileChange>) -> Step {
    let started = 1_797_880_000_000 + id * 600_000;
    let kind = match title {
        "Your edits" => StepKind::Yours,
        "Outside this session" => StepKind::Outside,
        _ if files.is_empty() => StepKind::FromHere,
        _ => StepKind::Message,
    };
    Step { id, kind, title: title.into(), started, files, answer: None, working: false, commit: None }
}

pub const LATEST: usize = 5;

pub fn session() -> Session {
    let mut session = Session {
        steps: vec![
            step(
                1,
                "Fix the login redirect, it loses the page I came from",
                parse(include_str!("../samples/login.diff")),
            ),
            step(2, "Your edits", parse(include_str!("../samples/yours.diff"))),
            step(3, "Move every handler to the new Failure type", huge()),
            step(4, "Why does publish retry twice?", vec![]),
            step(5, "Outside this session", parse(include_str!("../samples/outside.diff"))),
            step(
                6,
                "Add rate limiting to the API, 60 requests a minute per user",
                parse(include_str!("../samples/limits.diff")),
            ),
        ],
        id: "sample".into(),
        harness: "claude".into(),
        open: true,
        ..Default::default()
    };
    session.steps[3].answer = Some(
        "The queue client retries once on its own, and publish() retries once more around it. \
         The outer retry was added before the client had one, so it can go. No code was changed."
            .into(),
    );
    session.marks.extend([(0, 0), (0, 1), (1, 0), (5, 2)].map(|key| (key, Mark::Reviewed)));
    session.marks.insert((5, 1), Mark::Reopened);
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
    session
        .comments
        .insert(at(4, 0, 2), comment("Is this package still maintained?", CommentState::Failed, None, None));
    session.comments.insert(at(6, 0, 2), comment("I did not ask for this. Why 60?", CommentState::Unknown, None, None));
    session
}

/// The same session with the agent at work, after this many changes have landed.
pub fn working(landed: usize) -> Session {
    let mut session = session();
    let mut live = step(7, "Now do the same for logout", parse(include_str!("../samples/login.diff")));
    live.kind = StepKind::Message;
    live.working = true;
    for file in &mut live.files {
        file.path = file.path.replace("login", "logout");
    }
    live.files.truncate(landed);
    session.steps.push(live);
    session
}
