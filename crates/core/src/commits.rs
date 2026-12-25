//! Commits, read as if each one were a Step.

use crate::{Author, Error, Project, Result, Session, Step, StepKind};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Commit {
    pub id: String,
    pub title: String,
    pub author: String,
    /// Milliseconds since 1970.
    pub at: i64,
    /// What it is read against. None for the first commit.
    pub parent: Option<String>,
}

impl Commit {
    pub fn short(&self) -> &str {
        &self.id[..self.id.len().min(8)]
    }
    /// A number that is always the same for this commit, so comments and marks find it again.
    fn step(&self) -> i64 {
        i64::from_str_radix(&self.id[..15], 16).unwrap_or(1)
    }
}

/// More than this is not a review any more, and would take long to read.
const MOST: usize = 100;

impl Project {
    fn log(&self, args: &[&str]) -> Result<Vec<Commit>> {
        let shape = "--format=%H%x1f%P%x1f%at%x1f%an%x1f%s";
        let all = [&["-c", "log.showSignature=false", "log", "--no-color", "-z", shape], args].concat();
        let out = String::from_utf8_lossy(&self.camera.git(&all)?).into_owned();
        let read = |line: &str| {
            let mut parts = line.splitn(5, '\x1f');
            let mut next = || parts.next().map(String::from);
            let (id, parents, at) = (next()?, next()?, next()?);
            Some(Commit {
                id,
                // A merge is read against the branch it was merged into.
                parent: parents.split(' ').next().filter(|p| !p.is_empty()).map(String::from),
                at: at.parse::<i64>().ok()? * 1000,
                author: next()?,
                title: next()?,
            })
        };
        Ok(out.split('\0').filter_map(read).collect())
    }

    /// The latest commits of the current branch, the newest first.
    pub fn commits(&self) -> Vec<Commit> {
        // A repository without commits has none to show, which is not a failure.
        self.log(&["-n", "500", "HEAD", "--"]).unwrap_or_default()
    }

    fn commit(&self, name: &str) -> Result<String> {
        let asked = format!("{name}^{{commit}}");
        let found = self.camera.git(&["rev-parse", "--verify", "--quiet", "--end-of-options", &asked]);
        found.map(|id| String::from_utf8_lossy(&id).trim().into()).map_err(|_| Error::NoCommit(name.into()))
    }

    /// One commit, or a range such as `main..HEAD`, the oldest first.
    pub fn find_commits(&self, name: &str) -> Result<Vec<Commit>> {
        let end = |name: &str| self.commit(if name.is_empty() { "HEAD" } else { name });
        let found = if let Some((from, to)) = name.split_once("...") {
            let (from, to) = (end(from)?, end(to)?);
            let base = self.camera.git(&["merge-base", &from, &to]);
            let base = base.map_err(|_| Error::NoCommit(name.into()))?;
            let since = format!("^{}", String::from_utf8_lossy(&base).trim());
            self.log(&["--reverse", "--topo-order", &to, &since, "--"])?
        } else if let Some((from, to)) = name.split_once("..") {
            let to = end(to)?;
            // `first^..last` from the very first commit: nothing comes before it to leave out.
            let first =
                from.strip_suffix('^').is_some_and(|commit| self.commit(from).is_err() && self.commit(commit).is_ok());
            let since = if first { None } else { Some(format!("^{}", end(from)?)) };
            let args = ["--reverse", "--topo-order", &to].into_iter().chain(since.as_deref()).chain(["--"]);
            self.log(&args.collect::<Vec<_>>())?
        } else {
            self.log(&["-n", "1", &self.commit(name)?, "--"])?
        };
        match found.len() {
            0 => Err(Error::NoCommit(name.into())),
            count if count > MOST => Err(Error::TooManyCommits(count, MOST)),
            _ => Ok(found),
        }
    }

    /// These commits as a session of Steps.
    pub fn commit_steps(&mut self, name: &str) -> Result<Session> {
        self.reading();
        let mut steps = Vec::new();
        for commit in self.find_commits(name)? {
            let before = match &commit.parent {
                Some(parent) => parent.clone(),
                None => self.camera.nothing()?,
            };
            let mut files = (*self.diff(&before, &commit.id)?).clone();
            for file in &mut files {
                file.author = Author::Agent;
            }
            steps.push(Step {
                id: commit.step(),
                kind: StepKind::Commit,
                title: commit.title.clone(),
                started: commit.at,
                files,
                answer: None,
                working: false,
                commit: Some(commit),
            });
        }
        let id = format!("commits:{}", self.root().display());
        self.finish(Session { id, steps, ..Default::default() }, None)
    }
}
