//! What an adapter talks to: one JSON object per line, for as long as its session lives.
//! The adapter reports and submits. Everything that decides anything is on this side.
//!
//! | From the adapter | Carries |
//! |---|---|
//! | `hello` | `harness`, `session`, `cwd`, and the adapter's `protocol` |
//! | `turn-start` | `text`, and an `id`: wait for `go` with it before the agent works; no `id` if already working |
//! | `turn-released` | `id`, `waited`: whether `go` arrived before we let the agent work (since protocol 3) |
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
//! | `go` | `id`, the attempt to take a picture is over |
//! | `notice` | `why`, to show the person; the bridge keeps recording |
//! | `submit` | `id`, and the exact `text` to enter as the person's message |
//! | `problem` | `why`, to show the person; the bridge then ends |
//!
//! `protocol` counts the changes that one side cannot ignore in the other, so that an adapter newer
//! than its `bframe` says so instead of failing quietly. A bridge understands every older adapter;
//! one with no `protocol` is 0. 1: `turn-start` carries an `id`, answered with `go`. 2: `edited` may carry `paths`.
//! 3: confirm the turn's picture is in time with `turn-released`, before reporting any work from the turn.

use buildframe_core::{Ended, Error, Recorder, Result};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

const LOOK_EVERY: Duration = Duration::from_millis(20);
const BEAT_EVERY: Duration = Duration::from_secs(2);
/// See the table above. Raise it with a change an older adapter or bridge cannot ignore.
pub const PROTOCOL: u64 = 3;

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

struct Starting {
    id: u64,
    text: String,
    ours: bool,
    picture: Result<String>,
    typed: Option<String>,
}

struct Bridge {
    recorder: Recorder,
    confirms_release: bool,
    starting: Option<Starting>,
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
        let bridge = Bridge {
            recorder,
            confirms_release: hello["protocol"].as_u64().unwrap_or_default() >= 3,
            starting: None,
            handed: None,
            version: -1,
            look: true,
            beat: Instant::now(),
        };
        Ok((bridge, known))
    }

    fn step(&mut self, value: Option<&Value>) -> Result<Vec<Value>> {
        let mut replies = Vec::new();
        if let Some(value) = value {
            self.look = true;
            match self.hear(value, &mut replies) {
                Err(why @ Error::Git(_)) => missed_picture(&why, &mut replies),
                other => other?,
            }
            // The attempt is over. Even a failed picture must not hold up the agent.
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
        if self.starting.is_none() && (std::mem::take(&mut self.look) || version != self.version) {
            self.version = version;
            if let Some(message) = self.recorder.next_message()? {
                replies.push(json!({ "type": "submit", "id": message.id, "text": message.text }));
                self.handed = Some(message.text);
            }
        }
        Ok(replies)
    }

    fn hear(&mut self, value: &Value, replies: &mut Vec<Value>) -> Result<()> {
        let text = |key: &str| value[key].as_str().unwrap_or_default();
        match text("type") {
            "turn-start" => {
                let prompt = text("text");
                let ours = self.handed.take_if(|handed| handed == prompt).is_some();
                if !self.confirms_release {
                    return self.recorder.turn_started(prompt, ours);
                }
                let picture = self.recorder.picture_before_turn();
                if let Some(id) = value["id"].as_u64() {
                    if let Err(why) = &picture {
                        if !matches!(why, Error::Git(_)) {
                            return picture.map(|_| ());
                        }
                        missed_picture(why, replies);
                    }
                    self.starting = Some(Starting { id, text: prompt.into(), ours, picture, typed: None });
                    Ok(())
                } else {
                    // The adapter attached to a turn already in progress.
                    self.recorder.start_with_picture(prompt, ours, picture, false)
                }
            }
            "turn-released" => {
                let Some(start) = self.starting.take_if(|start| Some(start.id) == value["id"].as_u64()) else {
                    return Ok(());
                };
                let waited = value["waited"] == true;
                let already_warned = start.picture.is_err();
                if !waited && !already_warned {
                    let why = "The turn started before its first picture was confirmed. Changes in that picture have an unknown author.";
                    replies.push(json!({ "type": "notice", "why": why }));
                }
                let result = self.recorder.start_with_picture(&start.text, start.ours, start.picture, waited);
                if let Some(typed) = start.typed {
                    self.recorder.typed(&typed);
                }
                if already_warned && matches!(result, Err(Error::Git(_))) { Ok(()) } else { result }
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
                if let Some(start) = &mut self.starting {
                    start.typed = Some(text("text").into());
                } else {
                    self.recorder.typed(text("text"));
                }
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

fn missed_picture(why: &Error, replies: &mut Vec<Value>) {
    let why = format!("A picture was missed. Changes in the gap have an unknown author. {why}");
    replies.push(json!({ "type": "notice", "why": why }));
}
