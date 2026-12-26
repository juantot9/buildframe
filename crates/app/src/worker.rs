//! Reads the session in the background, so the screen never waits for Git.

use buildframe_core::{Project, Session, SessionInfo};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    /// The latest session, or what Git has not committed when there is none.
    Latest,
    Session(String),
    Git,
    /// A commit, or a range of them, as Git names it.
    Commits(String),
}

pub struct News {
    pub session: Session,
    pub sessions: Vec<SessionInfo>,
    /// How many saves this window had made when the reading began.
    pub saves: u64,
}

pub struct Worker {
    ask: Sender<Option<Source>>,
    pub saves: Arc<AtomicU64>,
}

const LOOK_EVERY: Duration = Duration::from_millis(40);
/// With no bridge to tell us, the working tree itself is looked at.
const GIT_EVERY: Duration = Duration::from_secs(2);

impl Worker {
    /// `tell` takes each reading, on the worker's thread. It says false once nobody listens.
    pub fn start(
        folder: PathBuf,
        home: PathBuf,
        source: Source,
        keep: Option<u32>,
        tell: impl Fn(Result<News, String>) -> bool + Send + 'static,
    ) -> Worker {
        let (ask, asked) = channel();
        let saves = Arc::new(AtomicU64::new(0));
        let shared = saves.clone();
        std::thread::spawn(move || {
            let work = || work(folder, home, source, keep, &tell, &asked, &shared).map_err(|why| why.to_string());
            // A thread that dies in silence would leave the screen showing old news.
            let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
            if let Err(why) = ended.unwrap_or_else(|_| Err("BuildFrame stopped reading the session.".into())) {
                tell(Err(why));
            }
        });
        Worker { ask, saves }
    }
    pub fn show(&self, source: Source) {
        let _ = self.ask.send(Some(source));
    }
    pub fn read_again(&self) {
        let _ = self.ask.send(None);
    }
}

fn work(
    folder: PathBuf,
    home: PathBuf,
    mut source: Source,
    keep: Option<u32>,
    tell: &impl Fn(Result<News, String>) -> bool,
    asked: &Receiver<Option<Source>>,
    saves: &AtomicU64,
) -> buildframe_core::Result<()> {
    let mut project = Project::open(&folder, &home)?;
    // Old sessions go first, so they are never shown only to vanish.
    if let Err(why) = project.clean(keep) {
        eprintln!("bframe: old sessions could not be cleaned up: {why}");
    }
    let mut last: Option<(Session, Vec<SessionInfo>)> = None;
    let mut looked = Instant::now();
    loop {
        let mut wanted = last.is_none() || project.changed();
        if source == Source::Git || source == Source::Latest {
            wanted |= looked.elapsed() > GIT_EVERY;
        }
        if wanted {
            looked = Instant::now();
            let saves = saves.load(Ordering::SeqCst);
            let sessions = project.sessions()?;
            // Deleted, here or by another window, or gone while the terminal was away.
            if matches!(&source, Source::Session(id) if !sessions.iter().any(|s| s.id == *id)) {
                source = Source::Latest;
            }
            if source == Source::Latest
                && let Some(latest) = sessions.first()
            {
                // From here on it stays with that one; the menu changes it.
                source = Source::Session(latest.id.clone());
            }
            let session = match &source {
                Source::Session(id) => project.session(id)?,
                Source::Latest | Source::Git => project.uncommitted()?,
                Source::Commits(name) => project.commit_steps(name)?,
            };
            // The list alone may change: a session that opens can take the comments written here.
            let read = (session, sessions);
            if last.as_ref() != Some(&read) {
                last = Some(read.clone());
                let (session, sessions) = read;
                crate::parsing::prepare(&session);
                if !tell(Ok(News { session, sessions, saves })) {
                    return Ok(());
                }
            }
        }
        match asked.recv_timeout(LOOK_EVERY) {
            Ok(other) => {
                source = other.unwrap_or(source);
                last = None;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}
