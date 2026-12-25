//! Sessions, Steps, storage and Git. The app and the bridge go through this crate
//! and never touch the database or Git themselves.

mod clear;
mod commits;
mod compose;
mod diff;
mod error;
mod git;
mod keep;
mod model;
mod notes;
mod project;
mod recent;
mod record;
mod store;
mod words;

pub use commits::Commit;
pub use error::{Error, Result};
pub use model::*;
pub use project::{Project, SessionInfo};
pub use record::{Ended, Handover, Recorder};
pub use store::home;
