use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// The folder is not inside a Git repository.
    NotARepository,
    /// Git is missing, or refused.
    Git(String),
    /// Git knows no commit or range by this name.
    NoCommit(String),
    /// How many there are, and how many can be read at once.
    TooManyCommits(usize, usize),
    /// A session cannot be deleted while its harness is recording it.
    StillRecording,
    Store(rusqlite::Error),
    Files(std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotARepository => write!(f, "This folder is not inside a Git repository."),
            Error::Git(why) => write!(f, "Git could not finish: {why}"),
            Error::NoCommit(name) => write!(f, "There is no commit or range called {name} here."),
            Error::TooManyCommits(count, most) => {
                write!(f, "That range has {count} commits. BuildFrame reads up to {most} at once.")
            }
            Error::StillRecording => {
                write!(
                    f,
                    "This session is still being recorded. End it in the agent, or run /buildframe off, then delete it."
                )
            }
            Error::Store(why) => write!(f, "The saved data could not be used: {why}"),
            Error::Files(why) => write!(f, "A file could not be used: {why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(why: rusqlite::Error) -> Self {
        Error::Store(why)
    }
}

impl From<std::io::Error> for Error {
    fn from(why: std::io::Error) -> Self {
        Error::Files(why)
    }
}
