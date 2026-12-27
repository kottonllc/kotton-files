// SPDX-License-Identifier: AGPL-3.0-or-later
//! The whole window: the sidebar, and beside it a folder or Recently deleted.

use std::time::Instant;

use crate::choices::{Does, WAIT};
use crate::deleted::Deleted;
use crate::window::{Store, Window};
use crate::words;

/// Somewhere a click can lead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Go {
    /// A folder, by its path. The top of the tree is the empty path.
    Folder(String),
    Deleted,
}

/// The folders at the top of the tree that have a row in the sidebar while they are there.
pub const PLACES: [&str; 2] = ["Documents", "Photos"];

#[derive(Debug, Default)]
pub struct Screen {
    pub window: Window,
    /// Recently deleted, while it is what the window shows.
    pub deleted: Option<Deleted>,
    /// Which of [`PLACES`] are there.
    places: [bool; PLACES.len()],
    /// Whether this app may see what was deleted.
    sees_deleted: bool,
    /// What the listings of each Recently deleted that was left add up to.
    left: u64,
    /// When the last question was asked.
    asked: Option<Instant>,
}

impl Screen {
    pub fn go(&mut self, store: &impl Store, to: &Go) {
        self.left += self.deleted.take().map_or(0, |deleted| deleted.listings());
        match to {
            Go::Folder(folder) => self.window.open(store, folder),
            Go::Deleted => self.deleted = Some(Deleted::open(store)),
        }
    }

    /// Do what a button says, to what is selected in what the window shows or to the open folder.
    ///
    /// Every question is asked and answered here, and a yes before it has been asked for [`WAIT`]
    /// does nothing. The `clock` is read after the question is there, so that a slow store takes
    /// none of that time.
    pub fn act(&mut self, store: &impl Store, does: Does, clock: impl Fn() -> Instant) {
        let waited = |asked| clock().duration_since(asked) >= WAIT;
        if does.confirms() && !self.asked.is_some_and(waited) {
            return;
        }
        match (&mut self.deleted, does) {
            (Some(deleted), Does::Ask) => deleted.ask(),
            (Some(deleted), Does::Delete) => deleted.delete_now(store),
            (Some(deleted), Does::PutBack) => deleted.put_back(store),
            (Some(deleted), Does::KeepBoth) => deleted.keep_both(store),
            (Some(deleted), Does::Cancel) => deleted.cancel(),
            (None, Does::Ask) => self.window.ask(),
            (None, Does::AskFolder) => self.window.ask_folder(),
            (None, Does::Delete) => self.window.delete(store),
            (None, Does::Cancel) => self.window.keep(),
            // Only a folder has the first, and only a deleted file the others.
            (Some(_), Does::AskFolder) | (None, Does::PutBack | Does::KeepBoth) => {}
        }
        if does.asks() {
            self.asked = Some(clock());
        }
    }

    /// How many times the store was asked to list what the window shows.
    pub fn listings(&self) -> u64 {
        let shown = self.deleted.as_ref().map_or(0, Deleted::listings);
        self.window.listings() + self.left + shown
    }

    /// Read again what the window shows, unless it was `just_read`, and what the sidebar does.
    /// Says whether any of it changed.
    pub fn look(&mut self, store: &impl Store, just_read: bool) -> bool {
        let places = PLACES.map(|place| store.is_folder(place));
        let sees_deleted = match store.deleted(None, 1) {
            Ok(_) => true,
            Err(answer) if words::refused(&answer) => false,
            // That it could not be asked now says nothing of whether it may be.
            Err(_) => self.sees_deleted,
        };
        let mut changed = (places, sees_deleted) != (self.places, self.sees_deleted);
        self.places = places;
        self.sees_deleted = sees_deleted;
        if self.deleted.is_some() && !sees_deleted {
            self.go(store, &Go::Folder(String::new()));
            return true;
        }
        if !just_read {
            changed |= match &mut self.deleted {
                Some(deleted) => deleted.refresh(store),
                None => self.window.refresh(store),
            };
        }
        changed
    }

    /// The rows of the sidebar: what each is called, where it leads, and whether the window is
    /// there. A folder with no row of its own is somewhere in the person's files.
    pub fn sidebar(&self) -> Vec<(&'static str, Go, bool)> {
        let inside = self.window.folder().split('/').next().unwrap_or_default();
        let here = |place: &str| self.deleted.is_none() && inside == place;
        let mut rows: Vec<_> = PLACES
            .into_iter()
            .zip(self.places)
            .filter(|(_, is_there)| *is_there)
            .map(|(place, _)| (place, Go::Folder(place.to_owned()), here(place)))
            .collect();
        let elsewhere = self.deleted.is_none() && !rows.iter().any(|(.., here)| *here);
        rows.insert(0, (words::TOP, Go::Folder(String::new()), elsewhere));
        if self.sees_deleted {
            rows.push((words::DELETED, Go::Deleted, self.deleted.is_some()));
        }
        rows
    }

    /// Whether a way to Recently deleted is offered beside the path, for a window with no room for
    /// the sidebar: where this app may see it, and is not there already.
    pub fn offers_deleted(&self) -> bool {
        self.sees_deleted && self.deleted.is_none()
    }

    /// Each step on the way to what the window shows, the top first.
    pub fn path(&self) -> Vec<(String, Go)> {
        if self.deleted.is_some() {
            return vec![
                (words::TOP.to_owned(), Go::Folder(String::new())),
                (words::DELETED.to_owned(), Go::Deleted),
            ];
        }
        let steps = self.window.path().into_iter();
        steps.map(|(name, to)| (name, Go::Folder(to))).collect()
    }
}
