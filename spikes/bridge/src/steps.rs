//! Rebuilds Steps from what was recorded, to see whether it is enough.

use crate::picture::Camera;
use crate::store;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

pub fn show(session: &str) {
    let db = store::open().unwrap();
    let root: String = db.query_row("select root from sessions where id = ?1", [session], |r| r.get(0)).unwrap();
    let camera = Camera::new(Path::new(&root), &store::home()).unwrap();
    let mut query = db
        .prepare("select at, 0, kind, body from events where session = ?1 union all select at, 1, why, tree from pictures where session = ?1 order by 1, 2")
        .unwrap();
    let all: Vec<(bool, String, String)> = query.query_map([session], |r| Ok((r.get::<_, i64>(1)? == 1, r.get(2)?, r.get(3)?))).unwrap().map(Result::unwrap).collect();
    let (mut last, mut before_tool, mut start) = (String::new(), String::new(), String::new());
    let mut title = String::new();
    let mut who: BTreeMap<String, String> = BTreeMap::new();
    let mut edited: Vec<String> = Vec::new();
    let mut command = String::new();
    for (picture, kind, body) in all {
        if !picture {
            let value: Value = serde_json::from_str(&body).unwrap_or_default();
            match kind.as_str() {
                "turn-start" => title = value["text"].as_str().unwrap_or("").into(),
                "edited" => {
                    let path = value["path"].as_str().unwrap_or("");
                    edited.push(Path::new(path).strip_prefix(&root).map(|p| p.display().to_string()).unwrap_or(path.into()));
                }
                "tool-start" => command = value["command"].as_str().unwrap_or("").into(),
                _ => {}
            }
            continue;
        }
        let between = if last.is_empty() || last == body { vec![] } else { camera.changed(&last, &body) };
        match kind.as_str() {
            "turn-start" => {
                if !between.is_empty() {
                    println!("STEP  Your edits\n        {}", between.join(", "));
                }
                start = body.clone();
                who.clear();
                edited.clear();
            }
            "back" if !between.is_empty() => println!("STEP  Outside this session\n        {}", between.join(", ")),
            "tool-start" => {
                before_tool = body.clone();
                for path in between {
                    let known = if edited.contains(&path) { "agent" } else { "unknown" };
                    who.insert(path, known.into());
                }
            }
            "tool-end" => {
                for path in camera.changed(&before_tool, &body) {
                    who.insert(path, format!("shell: {command}"));
                }
            }
            "turn-end" => {
                for path in between {
                    let known = if edited.contains(&path) { "agent" } else { "unknown" };
                    who.insert(path, known.into());
                }
                println!("STEP  {title}");
                for path in camera.changed(&start, &body) {
                    println!("        {path}  ({})", who.get(&path).map_or("unknown", |w| w));
                }
            }
            _ => {}
        }
        last = body;
    }
}
