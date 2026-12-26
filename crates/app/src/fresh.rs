//! What is new since the person last looked. A change is new until it was on screen and they moved past it. Only
//! their own keys and mouse count: with nobody there, what Follow shows stays new.

use crate::app::{App, Ask, Focus};
use buildframe_core::Place;
use std::collections::{BTreeMap, HashSet};

#[derive(Default)]
pub struct Fresh {
    known: HashSet<i64>,
    /// The new changes, by the place of their first line.
    places: BTreeMap<Place, i64>,
    /// The last key went through the new ones, one by one: what it left on the way still has its turn.
    jumped: bool,
}

impl App {
    /// A session was opened: what was looked at before now?
    pub fn start_looking(&mut self) {
        let present: Vec<i64> = self.session.change_keys().into_iter().map(|(_, key)| key).collect();
        // Commits and uncommitted changes are no session: only this window knows what was looked at.
        let loose = self.is_loose();
        let known = self.project.as_mut().filter(|_| !loose).map(|p| p.looked_at(&self.session.id, &present));
        self.fresh.known = match known {
            Some(Ok(known)) => known,
            Some(Err(why)) => {
                self.notice = Some(why.to_string());
                present.into_iter().collect()
            }
            None => present.into_iter().collect(),
        };
        self.find_fresh();
    }

    /// The session was read again.
    pub fn find_fresh(&mut self) {
        let keys = self.session.change_keys().into_iter();
        self.fresh.places = keys.filter(|(_, key)| !self.fresh.known.contains(key)).collect();
    }

    /// The new changes, the oldest first. One in a reviewed file is not new to anyone.
    pub fn fresh(&self) -> impl Iterator<Item = Place> + '_ {
        self.fresh.places.keys().copied().filter(|p| !self.session.is_reviewed(p.step, p.file))
    }
    pub fn is_fresh(&self, place: Place) -> bool {
        self.fresh.places.contains_key(&Place { line: 0, ..place }) && !self.session.is_reviewed(place.step, place.file)
    }
    pub fn fresh_in(&self, step: usize) -> usize {
        self.fresh().filter(|p| p.step == step).count()
    }

    /// The new changes the person has in front of them.
    pub fn in_front(&self) -> HashSet<i64> {
        let leaving = self.quit || matches!(self.ask, Some(Ask::Show(_)));
        if self.fresh.places.is_empty() || self.session.steps.is_empty() || self.focus == Focus::Overview || leaving {
            return HashSet::new();
        }
        let rows = self.rows();
        let (top, height) = (self.top(&rows) as usize, self.geometry().reader.height as usize);
        let places = rows.iter().skip(top).take(height).flat_map(|r| r.other.into_iter().chain(r.place));
        places.filter_map(|p| self.fresh.places.get(&Place { line: 0, ..p }).copied()).collect()
    }

    /// After a key or the mouse: what was in front and is not any more has been looked at.
    pub fn moved_past(&mut self, before: HashSet<i64>) {
        let jumped = std::mem::take(&mut self.fresh.jumped);
        if self.fresh.places.is_empty() {
            return;
        }
        let now = if jumped { before.clone() } else { self.in_front() };
        // If a reviewed file changes again, only what changed is new.
        let reviewed = self.fresh.places.iter().filter(|(p, _)| self.session.is_reviewed(p.step, p.file));
        let past: Vec<i64> = before.difference(&now).chain(reviewed.map(|(_, key)| key)).copied().collect();
        self.look_at(past);
    }

    fn look_at(&mut self, keys: Vec<i64>) {
        if keys.is_empty() {
            return;
        }
        let loose = self.is_loose();
        if let Some(project) = self.project.as_mut().filter(|_| !loose)
            && let Err(why) = project.look_at(&self.session.id, &keys)
        {
            self.notice = Some(why.to_string());
        }
        self.fresh.known.extend(&keys);
        self.fresh.places.retain(|_, key| !keys.contains(key));
    }

    /// Goes to the oldest new change, or from there to the next: the oldest has been looked at then.
    pub fn go_fresh(&mut self) {
        let here = Place { line: 0, ..self.cursor };
        let oldest = self.fresh().next();
        if oldest == Some(here) {
            self.look_at(self.fresh.places.get(&here).copied().into_iter().collect());
        }
        self.fresh.jumped = true;
        let next = self.fresh().next();
        match next {
            Some(place) => self.go(place),
            None => self.notice = Some("Nothing else is new since you last looked.".into()),
        }
    }

    pub fn all_looked_at(&mut self) {
        self.look_at(self.fresh.places.values().copied().collect());
        self.notice = Some("Nothing is new now. What changes from here on will be.".into());
    }
}
