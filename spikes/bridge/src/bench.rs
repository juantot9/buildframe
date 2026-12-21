//! Measurements: delivery with several writers, and pictures of a large repository.

use crate::picture::Camera;
use crate::store::{self, now};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

fn spread(name: &str, mut all: Vec<i64>) {
    all.sort();
    let at = |share: f64| all[((all.len() - 1) as f64 * share) as usize] as f64 / 1000.0;
    println!("{name}: median {:.1} ms, 95% {:.1} ms, worst {:.1} ms ({} runs)", at(0.5), at(0.95), at(1.0), all.len());
}

/// Another process that records like a busy session.
pub fn writer(seconds: u64) {
    let db = store::open().unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(seconds);
    let mut count = 0;
    while std::time::Instant::now() < end {
        store::event(&db, "noise", "edited", &"x".repeat(2000)).unwrap();
        count += 1;
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("a writer saved {count} events, none refused");
}

pub fn delivery() {
    let me = std::env::current_exe().unwrap();
    for writers in [0, 4] {
        let noise: Vec<_> = (0..writers).map(|_| Command::new(&me).args(["bench-writers", "6"]).spawn().unwrap()).collect();
        let mut child = Command::new(&me).arg("bridge").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut tell = |v: Value| writeln!(input, "{v}").unwrap();
        tell(json!({ "type": "hello", "session": format!("bench-{writers}"), "cwd": "/", "harness": "bench" }));
        output.next();
        let db = store::open().unwrap();
        let (mut saving, mut arriving) = (vec![], vec![]);
        for n in 0..60 {
            std::thread::sleep(Duration::from_millis(25));
            let start = now();
            store::send(&db, &format!("bench-{writers}"), "hello").unwrap();
            saving.push(now() - start);
            let line: Value = serde_json::from_str(&output.next().unwrap().unwrap()).unwrap();
            arriving.push(now() - start);
            assert_eq!(line["type"], "submit");
            tell(json!({ "type": "turn-start", "ours": true, "turn": n }));
            tell(json!({ "type": "turn-end", "reason": "answer" }));
        }
        drop(input);
        child.wait().unwrap();
        println!("with {writers} other processes writing");
        spread("  save a message", saving);
        spread("  press send to adapter has it", arriving);
        noise.into_iter().for_each(|mut c| {
            c.wait().unwrap();
        });
    }
}

pub fn pictures(repo: &str) {
    let camera = Camera::new(Path::new(repo), &store::home()).unwrap();
    println!("first picture: {:.0} ms", camera.take().unwrap().1 as f64 / 1000.0);
    spread("nothing changed", (0..15).map(|_| camera.take().unwrap().1).collect());
    let files = camera.git(&["ls-files"]).unwrap();
    let files: Vec<&str> = files.lines().collect();
    let mut one = vec![];
    for n in 0..15 {
        std::fs::write(Path::new(repo).join(files[n * 7]), format!("changed {n}\n")).unwrap();
        one.push(camera.take().unwrap().1);
    }
    spread("one file changed", one);
    for (n, file) in files.iter().take(300).enumerate() {
        std::fs::write(Path::new(repo).join(file), format!("many {n}\n")).unwrap();
    }
    println!("300 files changed: {:.0} ms", camera.take().unwrap().1 as f64 / 1000.0);
}
