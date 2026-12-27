//! What an adapter talks to: one JSON object per line, for as long as its session lives.
//! The adapter reports and submits. Everything that decides anything is on this side.
//!
//! | From the adapter | Carries |
//! |---|---|
//! | `hello` | `harness`, `session`, `cwd`, and the adapter's `protocol` |
//! | `turn-start` | `text`, and an `id`: wait for `go` with it before the agent works |
//! | `edited` | `path`, after the agent's own edit tool wrote a file; or `paths`, with those still being written |
//! | `shell-start` | `id`, `command`; wait for `go` with the same `id` |
//! | `shell-end` | |
//! | `typed` | `text` the person entered while a turn was running |
//! | `turn-end` | `reason`: `answer`, `stopped` or `failed`, and the `answer` |
//! | `refused` | the harness did not take the last `submit` |
//!
//! | To the adapter | Carries |
//! |---|---|
//! | `ready` | `known`: this session was recorded before; this bridge's `protocol` |
//! | `go` | `id` |
//! | `submit` | `id`, and the exact `text` to enter as the person's message |
//! | `problem` | `why`, to show the person; the bridge then ends |
//!
//! `protocol` counts the changes that one side cannot ignore in the other, so that an adapter newer
//! than its `bframe` says so instead of failing quietly. A bridge understands every older adapter;
//! one with no `protocol` is 0. 1: `turn-start` carries an `id`, answered with `go`. 2: `edited` may carry `paths`.

use buildframe_core::{Ended, Error, Recorder, Result};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

const LOOK_EVERY: Duration = Duration::from_millis(20);
const BEAT_EVERY: Duration = Duration::from_secs(2);
/// See the table above. Raise it with a change an older adapter or bridge cannot ignore.
pub const PROTOCOL: u64 = 2;

/// Runs until the adapter closes its side.
pub fn run(input: impl BufRead + Send + 'static, mut output: impl Write, home: &Path) -> std::io::Result<()> {
    let (tx, rx) = channel::<String>();
    std::thread::spawn(move || input.lines().map_while(|l| l.ok()).try_for_each(|line| tx.send(line)));
    let mut say = |value: Value| -> std::io::Result<()> {
        writeln!(output, "{value}")?;
        output.flush()
    };
    let mut bridge: Option<Bridge> = None;
    loop {
        let heard = match rx.recv_timeout(LOOK_EVERY) {
            Ok(line) => Some(line),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        // A line we cannot read is skipped: a newer adapter may say more than we know.
        let value: Option<Value> = heard.and_then(|line| serde_json::from_str(&line).ok());
        let replies = match (&mut bridge, value) {
            (None, Some(value)) if value["type"] == "hello" => match Bridge::open(&value, home) {
                Ok((opened, known)) => {
                    bridge = Some(opened);
                    Ok(vec![json!({ "type": "ready", "known": known, "protocol": PROTOCOL })])
                }
                Err(why) => Err(why),
            },
            (None, _) => Ok(vec![]),
            (Some(bridge), value) => bridge.step(value.as_ref()),
        };
        match replies {
            Ok(replies) => replies.into_iter().try_for_each(&mut say)?,
            Err(why) => return say(json!({ "type": "problem", "why": why.to_string() })),
        }
    }
}

struct Bridge {
    recorder: Recorder,
    handed: Option<String>,
    version: i64,
    /// Something happened here that may have freed the session.
    look: bool,
    beat: Instant,
}

impl Bridge {
    fn open(hello: &Value, home: &Path) -> Result<(Bridge, bool)> {
        let text = |key: &str| hello[key].as_str().unwrap_or_default();
        let (recorder, known) = Recorder::open(home, text("session"), text("harness"), Path::new(text("cwd")))?;
        Ok((Bridge { recorder, handed: None, version: -1, look: true, beat: Instant::now() }, known))
    }

    fn step(&mut self, value: Option<&Value>) -> Result<Vec<Value>> {
        let mut replies = Vec::new();
        if let Some(value) = value {
            self.look = true;
            match self.hear(value) {
                // One picture that failed must not end the recording of the session.
                Err(Error::Git(why)) => eprintln!("bframe: {why}"),
                other => other?,
            }
            // The picture is taken: what changes next belongs to the command, or to the turn. An agent
            // that edited before its turn's first picture would have its change counted as the person's.
            // An adapter older than the turn's `id` does not wait for this `go`, so it gets none.
            let turn = value["type"] == "turn-start" && value.get("id").is_some();
            if value["type"] == "shell-start" || turn {
                replies.push(json!({ "type": "go", "id": value["id"] }));
            }
        }
        if self.beat.elapsed() > BEAT_EVERY {
            self.beat = Instant::now();
            self.look = true;
            self.recorder.beat()?;
        }
        let version = self.recorder.version()?;
        if std::mem::take(&mut self.look) || version != self.version {
            self.version = version;
            if let Some(message) = self.recorder.next_message()? {
                replies.push(json!({ "type": "submit", "id": message.id, "text": message.text }));
                self.handed = Some(message.text);
            }
        }
        Ok(replies)
    }

    fn hear(&mut self, value: &Value) -> Result<()> {
        let text = |key: &str| value[key].as_str().unwrap_or_default();
        match text("type") {
            "turn-start" => {
                let ours = self.handed.take_if(|handed| handed == text("text")).is_some();
                self.recorder.turn_started(text("text"), ours)
            }
            "edited" => match value["paths"].as_array() {
                Some(paths) => {
                    self.recorder.edited_together(&paths.iter().filter_map(Value::as_str).collect::<Vec<_>>())
                }
                None => self.recorder.edited(text("path")),
            },
            "shell-start" => self.recorder.shell_starting(text("command")),
            "shell-end" => self.recorder.shell_ended(),
            "typed" => {
                self.recorder.typed(text("text"));
                Ok(())
            }
            "turn-end" => {
                let how = match text("reason") {
                    "answer" => Ended::Answered,
                    "stopped" => Ended::Stopped,
                    _ => Ended::Failed,
                };
                self.recorder.turn_ended(how, value["answer"].as_str())
            }
            "refused" => {
                self.handed = None;
                self.recorder.refused()
            }
            _ => Ok(()),
        }
    }
}
