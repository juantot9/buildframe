//! A turn begins even if we cannot tell what was on disk before the agent went to work.

use super::{Ended, Error, Recorder, Result};

impl Recorder {
    /// A turn began. Older callers do not report whether they waited for its picture.
    pub fn turn_started(&mut self, text: &str, ours: bool) -> Result<()> {
        let picture = self.picture_before_turn();
        self.start_with_picture(text, ours, picture, true)
    }

    /// Take the picture before letting the agent go on.
    pub fn picture_before_turn(&mut self) -> Result<String> {
        if self.step.is_some() {
            self.turn_ended(Ended::Failed, None)?;
        }
        self.camera.picture()
    }

    /// The bridge can only credit changes to the person if the adapter was still waiting for the picture.
    pub fn start_with_picture(&mut self, text: &str, ours: bool, picture: Result<String>, waited: bool) -> Result<()> {
        let picture = if waited && !self.uncertain {
            picture
                .and_then(|tree| {
                    self.between(&tree, "yours", "Your edits")?;
                    self.keep(&tree)
                })
                .map(|()| None)
        } else {
            self.uncertain = true;
            picture.map(Some)
        };
        if let Err(why) = &picture {
            if !matches!(why, Error::Git(_)) {
                return picture.map(|_| ());
            }
            self.uncertain = true;
        }
        self.start_step(text, ours)?;
        if let Some(tree) = picture? {
            self.record_picture(&tree, None)?;
        }
        Ok(())
    }
}
