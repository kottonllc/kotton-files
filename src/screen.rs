// SPDX-License-Identifier: AGPL-3.0-or-later
//! The whole window: the sidebar, and beside it a folder or Trash.

use std::time::Instant;

use kotton_sdk::fs::{OutsideState, Transfer, TransferDirection, TransferState};

use crate::choices::{Does, WAIT};
use crate::deleted::Deleted;
use crate::outside::{At, Dir, Outside};
use crate::window::{Store, Strip, Window};
use crate::words::{self, Line};

/// Somewhere a click can lead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Go {
    /// A folder, by its path. The top of the tree is the empty path.
    Folder(String),
    Deleted,
}

/// The folders at the top of the tree that have a row in the sidebar while they are there.
pub const PLACES: [&str; 2] = ["Documents", "Photos"];

/// What a transfer that is over is to the screen. Kotton answers with it until another begins.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Over {
    /// Not yet said.
    #[default]
    News,
    /// Said already, so that a line put away does not come back.
    Said,
    /// Another was asked for since. The ask leaves with the answer to the click, so until Kotton
    /// says that something changed, what is over is the one before.
    Before,
}

#[derive(Debug, Default)]
pub struct Screen {
    pub window: Window,
    /// Trash, while it is what the window shows.
    pub deleted: Option<Deleted>,
    /// Which of [`PLACES`] are there.
    places: [bool; PLACES.len()],
    /// Whether this app may see what was deleted.
    sees_deleted: bool,
    /// What the listings of each Trash that was left add up to.
    left: u64,
    /// When the last question was asked.
    asked: Option<Instant>,
    /// What the panel says of a transfer.
    line: Option<Line>,
    /// Whether files are being copied.
    copying: bool,
    over: Over,
    /// The files open in another program.
    outside: Outside,
}

impl Screen {
    pub fn go(&mut self, store: &impl Store, to: &Go) {
        self.put_away();
        self.show(store, to);
    }

    fn show(&mut self, store: &impl Store, to: &Go) {
        self.left += self.deleted.take().map_or(0, |deleted| deleted.listings());
        match to {
            Go::Folder(folder) => self.window.open(store, folder),
            Go::Deleted => self.deleted = Some(Deleted::open(store)),
        }
    }

    /// Select a row by its path, or a deleted file by its id, or open a folder.
    pub fn press(&mut self, store: &impl Store, row: &str) {
        self.put_away();
        match &mut self.deleted {
            Some(deleted) => deleted.press(row),
            None => self.window.press(store, row),
        }
    }

    /// Draw more rows of the list, or try again to read it.
    pub fn more(&mut self, store: &impl Store) {
        self.put_away();
        match &mut self.deleted {
            Some(deleted) => deleted.more(store),
            None => self.window.more(store),
        }
    }

    /// Do what a button says, to what is selected in what the window shows or to the open folder.
    ///
    /// Every question is asked and answered here, and a yes before it has been asked for [`WAIT`]
    /// does nothing. The `clock` is read after the question is there, so that a slow store takes
    /// none of that time.
    pub fn act(&mut self, store: &impl Store, does: Does, clock: impl Fn() -> Instant) {
        self.put_away();
        let waited = |asked| clock().duration_since(asked) >= WAIT;
        if does.confirms() && !self.asked.is_some_and(waited) {
            return;
        }
        if matches!(does, Does::Ask | Does::Delete) && self.keeps() {
            return;
        }
        match (&mut self.deleted, does) {
            (Some(deleted), Does::Ask) => deleted.ask(),
            (Some(deleted), Does::Delete) => deleted.delete_now(store),
            (Some(deleted), Does::PutBack) => deleted.put_back(store),
            (Some(deleted), Does::KeepBoth) => deleted.keep_both(store),
            (Some(deleted), Does::Cancel) => deleted.cancel(),
            (None, Does::Import) => self.ask_transfer(store, TransferDirection::BringingIn),
            (None, Does::Export) => self.ask_transfer(store, TransferDirection::SavingOut),
            (None, Does::OpenOutside | Does::CloseOutside) => self.act_outside(store, does),
            (None, Does::Ask) => self.window.ask(),
            (None, Does::AskFolder) => self.window.ask_folder(),
            (None, Does::Delete) => self.window.delete(store),
            (None, Does::Cancel) => self.window.keep(),
            // Only a folder and its files have the first, and only a deleted file the others.
            (
                Some(_),
                Does::AskFolder
                | Does::Import
                | Does::Export
                | Does::OpenOutside
                | Does::CloseOutside,
            )
            | (None, Does::PutBack | Does::KeepBoth) => {}
        }
        if does.asks() {
            self.asked = Some(clock());
        }
    }

    /// Ask for files to be brought into the open folder, or for a copy of the selected file. One
    /// transfer is at a time, and beside one that is not over nothing is asked.
    fn ask_transfer(&mut self, store: &impl Store, way: TransferDirection) {
        self.hear(store);
        let stands = store.transfer().map(|transfer| transfer.state);
        if stands.is_some_and(|state| !matches!(state, TransferState::Over(_))) {
            return;
        }
        let asked = match way {
            TransferDirection::BringingIn => store.import_into(self.window.folder()),
            TransferDirection::SavingOut => match self.window.strip() {
                Some((file, Strip::About | Strip::Kept(_))) if !file.is_dir => {
                    store.export_copy(std::slice::from_ref(&file.path))
                }
                _ => return,
            },
        };
        match asked {
            Ok(()) => {
                self.line = None;
                self.over = Over::Before;
            }
            Err(answer) => self.line = Some(words::unasked(&answer, way)),
        }
    }

    /// Whether the selected file is not deleted for now, which is then said, and a question about it
    /// taken away.
    fn keeps(&mut self) -> bool {
        let file = match self.window.strip() {
            Some((file, _)) if self.deleted.is_none() && !file.is_dir => at(&file.path),
            _ => return false,
        };
        let keeps = self.outside.keeps(&file);
        if keeps {
            self.window.keep();
        }
        keeps
    }

    /// Ask that the selected file be opened in another program, or say that the person is done with
    /// it there, whichever is offered.
    fn act_outside(&mut self, store: &impl Store, does: Does) {
        if self.outside() != Some(does) {
            return;
        }
        let Some((file, Strip::About | Strip::Kept(_))) = self.window.strip() else {
            return;
        };
        let at = at(&file.path);
        match does {
            Does::CloseOutside => self.outside.close(store, &at),
            _ => self.outside.open(store, at),
        }
    }

    /// Ask how the transfer stands, and say whether that is news.
    fn hear(&mut self, store: &impl Store) -> bool {
        let (line, copying, over) = match store.transfer() {
            Some(Transfer { direction, state }) => match state {
                TransferState::Choosing => (None, false, Over::News),
                TransferState::Running(files) => {
                    (Some(words::copying(direction, files)), true, Over::News)
                }
                TransferState::Over(_) if self.over != Over::News => return false,
                TransferState::Over(end) => (words::copied(direction, &end), false, Over::Said),
            },
            // What was said of one that is over stays, and one that ran is not said to still.
            None if self.copying => (None, false, Over::News),
            None => return false,
        };
        let news = (&line, copying, over) != (&self.line, self.copying, self.over);
        (self.line, self.copying, self.over) = (line, copying, over);
        news
    }

    /// Kotton said that the transfer changed. Read how it stands, and what the window shows.
    /// Says whether any of it changed.
    pub fn told(&mut self, store: &impl Store) -> bool {
        if self.over == Over::Before {
            self.over = Over::News;
        }
        self.look(store, false)
    }

    /// Kotton said that a file open in another program changed. Read how each stands, and what the
    /// window shows. Says whether any of it changed.
    pub fn told_outside(&mut self, store: &impl Store) -> bool {
        self.outside.changed();
        self.look(store, false)
    }

    /// Take away how the last transfer ended and what did not open, which a click on anything else does. That files are
    /// being copied stays said.
    fn put_away(&mut self) {
        if !self.copying {
            self.line = None;
        }
        self.outside.put_away();
    }

    /// What the panel says of a transfer.
    pub fn line(&self) -> Option<&Line> {
        self.line.as_ref()
    }

    /// Whether files can be brought in: beside the path of a folder, while none are being copied.
    pub fn imports(&self) -> bool {
        self.deleted.is_none() && !self.copying
    }

    /// Whether a copy of what is selected can be saved out: of a file, while none are being
    /// copied.
    pub fn exports(&self) -> bool {
        let file = self.window.strip().is_some_and(|(entry, _)| !entry.is_dir);
        self.imports() && file
    }

    /// What is told of files opened in another program: one that did not open, whose save came
    /// back or did not, that is done with, or that is not deleted yet.
    pub fn told_of_outside(&self) -> &[Line] {
        self.outside.told()
    }

    /// Which can be done with what is selected: to open it in another program, or to be done with it
    /// there. Neither, with a folder, in Trash, or while the person is being asked.
    pub fn outside(&self) -> Option<Does> {
        let (file, _) = self.window.strip()?;
        if self.deleted.is_some() || file.is_dir {
            return None;
        }
        match self.stands_outside(&file.path) {
            Some(OutsideState::Asking) => None,
            Some(OutsideState::Open) => Some(Does::CloseOutside),
            _ => Some(Does::OpenOutside),
        }
    }

    /// How a file stands in another program, or `None` where it was not asked for.
    pub fn stands_outside(&self, path: &str) -> Option<OutsideState> {
        self.outside.state(&at(path))
    }

    /// How many times the store was asked to list what the window shows.
    pub fn listings(&self) -> u64 {
        let shown = self.deleted.as_ref().map_or(0, Deleted::listings);
        self.window.listings() + self.left + shown
    }

    /// Read how the transfer and the files open in another program stand, what the window shows,
    /// unless it was `just_read` and none of those changed, and what the sidebar does. Says whether any of it changed.
    pub fn look(&mut self, store: &impl Store, just_read: bool) -> bool {
        let news = self.hear(store) | self.outside.hear(store);
        let places = PLACES.map(|place| store.is_folder(place));
        let sees_deleted = match store.deleted(None, 1) {
            Ok(_) => true,
            Err(answer) if words::refused(&answer) => false,
            // That it could not be asked now says nothing of whether it may be.
            Err(_) => self.sees_deleted,
        };
        let mut changed = news || (places, sees_deleted) != (self.places, self.sees_deleted);
        self.places = places;
        self.sees_deleted = sees_deleted;
        if self.deleted.is_some() && !sees_deleted {
            self.show(store, &Go::Folder(String::new()));
            return true;
        }
        if news || !just_read {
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

    /// Whether a way to Trash is offered beside the path, for a window with no room for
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

/// Where a file of the tree on show is.
fn at(path: &str) -> At {
    At {
        dir: Dir::Root,
        path: path.to_owned(),
    }
}
