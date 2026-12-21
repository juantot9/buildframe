//! Sessions, Steps, storage and Git. The app and the bridge go through this crate
//! and never touch the database or Git themselves.

mod compose;
mod diff;
mod error;
mod git;
mod model;
mod notes;
mod project;
mod record;
mod store;
mod words;

pub use error::{Error, Result};
pub use model::*;
pub use project::{Project, SessionInfo};
pub use record::{Ended, Handover, Recorder};
pub use store::home;
