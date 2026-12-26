//! Times programs from outside, on a real pseudo-terminal: `measure <word on the first screen> <program>...`

use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Input = Arc<Mutex<Box<dyn Write + Send>>>;

/// What a terminal answers. Without it a program waits for its own timeout.
fn answer(seen: &mut String, input: &Input) {
    let mut say = |ask: &str, reply: &str| {
        while let Some(at) = seen.find(ask) {
            seen.replace_range(at..at + ask.len(), "");
            input.lock().unwrap().write_all(reply.as_bytes()).unwrap();
        }
    };
    say("\x1b[6n", "\x1b[1;1R");
    say("\x1b[c", "\x1b[?62;22c");
    for end in ["\x07", "\x1b\\"] {
        say(&format!("\x1b]10;?{end}"), "\x1b]10;rgb:d8d8/dede/e9e9\x1b\\");
        say(&format!("\x1b]11;?{end}"), "\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\");
        for n in 1..=6 {
            say(&format!("\x1b]4;{n};?{end}"), &format!("\x1b]4;{n};rgb:8080/9090/a0a0\x1b\\"));
        }
    }
}

/// Waits until nothing more comes. Says when the last output came, and how much there was.
fn quiet(output: &Receiver<(Instant, usize)>, wait: u64) -> (Option<Instant>, usize) {
    let (mut last, mut bytes) = (None, 0);
    while let Ok((at, count)) = output.recv_timeout(Duration::from_millis(wait)) {
        (last, bytes) = (Some(at), bytes + count);
    }
    (last, bytes)
}

fn report(what: &str, mut times: Vec<f64>) {
    times.sort_by(f64::total_cmp);
    let at = |share: f64| times[((times.len() - 1) as f64 * share).round() as usize];
    println!("  {what:<22} median {:>6.1} ms   90% {:>6.1} ms   n={}", at(0.5), at(0.9), times.len());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = args[0].clone();
    let mut all: Vec<[Vec<f64>; 4]> = args[1..].iter().map(|_| Default::default()).collect();
    // The programs take turns, so a busy moment does not fall on one of them.
    for round in 0..12 {
        for (program, times) in args[1..].iter().zip(&mut all) {
            let pty =
                native_pty_system().openpty(PtySize { rows: 40, cols: 120, pixel_width: 0, pixel_height: 0 }).unwrap();
            let input: Input = Arc::new(Mutex::new(pty.master.take_writer().unwrap()));
            let mut reader = pty.master.try_clone_reader().unwrap();
            let (send, output) = channel();
            let (shown, first) = channel();
            let (word, replies) = (word.clone(), Arc::clone(&input));
            std::thread::spawn(move || {
                let (mut buffer, mut seen, mut found) = ([0u8; 65536], String::new(), false);
                while let Ok(count @ 1..) = reader.read(&mut buffer) {
                    let now = Instant::now();
                    seen.push_str(&String::from_utf8_lossy(&buffer[..count]));
                    answer(&mut seen, &replies);
                    if !found && seen.contains(&word) {
                        found = true;
                        let _ = shown.send(now);
                    }
                    let _ = send.send((now, count));
                }
            });
            let mut command = CommandBuilder::new(program);
            command.env_remove("NO_COLOR");
            command.env("TERM", "xterm-256color");
            command.env("COLORTERM", "truecolor");
            let start = Instant::now();
            let mut child = pty.slave.spawn_command(command).unwrap();
            let ready = first.recv_timeout(Duration::from_secs(5)).expect("the first screen");
            // The first start of each also loads it from disk.
            if round > 0 {
                times[0].push((ready - start).as_secs_f64() * 1e3);
            }
            quiet(&output, 150);
            let press = |keys: &str, into: &mut Vec<f64>, size: &mut Vec<f64>| {
                for key in keys.chars() {
                    let sent = Instant::now();
                    input.lock().unwrap().write_all(key.to_string().as_bytes()).unwrap();
                    // The whole frame, not its first bytes.
                    let Ok((first, count)) = output.recv_timeout(Duration::from_millis(500)) else { continue };
                    let (last, more) = quiet(&output, 30);
                    into.push((last.unwrap_or(first) - sent).as_secs_f64() * 1e3);
                    size.push((count + more) as f64);
                }
            };
            let [_, moves, typed, bytes] = times;
            press("jjjjjkkkkk", moves, bytes);
            press("jc", &mut vec![], &mut vec![]);
            press("typing", typed, &mut vec![]);
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    for (program, [start, moves, typed, mut bytes]) in args[1..].iter().zip(all) {
        println!("{program}");
        report("start to first screen", start);
        report("j or k to output", moves);
        report("typed letter to output", typed);
        bytes.sort_by(f64::total_cmp);
        println!("  bytes for one j or k   median {}", bytes[bytes.len() / 2]);
    }
}
