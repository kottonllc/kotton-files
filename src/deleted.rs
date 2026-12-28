// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Trash shows, and what each click does to it.

use std::rc::Rc;

use crate::window::{Body, End, Store, PAGE, STEP};
use crate::words;

/// The most second names tried for a file that is kept beside another.
pub const TRIES: u32 = 20;

/// A file that was deleted and is still kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// What it is put back or deleted by.
    pub id: String,
    /// Where it was, from the top of the tree.
    pub path: String,
    pub size: u64,
    /// When it was deleted, and when it goes for good.
    pub deleted: u64,
    pub expires: u64,
}

impl Kept {
    pub fn name(&self) -> &str {
        self.path
            .rsplit_once('/')
            .map_or(&self.path, |(_, name)| name)
    }

    /// The folder it was in.
    pub fn place(&self) -> &str {
        self.path
            .rsplit_once('/')
            .map_or(words::TOP, |(place, _)| place)
    }
}

/// How it is with the selected file.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Picked {
    /// Nothing is asked or said of it.
    #[default]
    Quiet,
    /// Whether to delete it for good.
    Asking,
    /// Something else is where it was. Whether to keep both.
    Taken,
    /// Why nothing was done with it.
    Failed(&'static str),
    /// It is no longer kept, so its row is gone and there is nothing to press.
    Gone,
}

/// Whether a deleted file is in the store's list, read as far as it or to the end.
fn still_kept(store: &impl Store, id: &str) -> Result<bool, String> {
    let mut after: Option<String> = None;
    loop {
        let page = store.deleted(after.as_deref(), PAGE)?;
        if page.iter().any(|file| file.id == id) {
            return Ok(true);
        }
        match page.last() {
            Some(last) if page.len() >= PAGE => after = Some(last.id.clone()),
            _ => return Ok(false),
        }
    }
}

/// The list of what was deleted, newest first.
#[derive(Debug, Default)]
pub struct Deleted {
    files: Vec<Rc<Kept>>,
    /// Whether the store may have files after the last of those.
    unread: bool,
    /// How many of `files` are drawn, at most.
    drawn: usize,
    trouble: Option<&'static str>,
    /// Whether that is that this app may not see the list.
    refused: bool,
    /// How many times the store was asked for the list.
    listings: u64,
    chosen: Option<Rc<Kept>>,
    stands: Picked,
}

impl Deleted {
    pub fn open(store: &impl Store) -> Deleted {
        let mut deleted = Deleted {
            drawn: STEP,
            ..Deleted::default()
        };
        deleted.refresh(store);
        deleted
    }

    /// As much of the list as reaches past the rows drawn, and whether there may be more.
    fn read(&self, store: &impl Store) -> Result<(Vec<Rc<Kept>>, bool), String> {
        let mut files: Vec<Rc<Kept>> = Vec::new();
        loop {
            let after = files.last().map(|file| file.id.clone());
            let page = store.deleted(after.as_deref(), PAGE)?;
            let full = page.len() >= PAGE;
            files.extend(page.into_iter().map(Rc::new));
            if !full || files.len() > self.drawn {
                return Ok((files, full));
            }
        }
    }

    /// Read the list again, and say whether the screen changed. The rows drawn stay drawn, and
    /// the selection stays while its file is kept. When the list cannot be read the rows stay,
    /// and why is said under them.
    pub fn refresh(&mut self, store: &impl Store) -> bool {
        self.listings += 1;
        let (files, unread) = match self.read(store) {
            Ok(read) => read,
            Err(answer) => {
                self.refused = words::refused(&answer);
                let why = Some(words::deleted_not_listed(&answer));
                return std::mem::replace(&mut self.trouble, why) != why;
            }
        };
        self.refused = false;
        let cleared = self.trouble.take().is_some();
        if files == self.files && unread == self.unread {
            return cleared;
        }
        self.files = files;
        self.unread = unread;
        if let Some(chosen) = &self.chosen {
            if self.files.iter().any(|file| file.id == chosen.id) {
                if self.stands == Picked::Gone {
                    self.stands = Picked::Quiet;
                }
            } else if !self.unread {
                self.stands = Picked::Gone;
            }
        }
        true
    }

    /// Draw [`STEP`] more rows. After a list that could not be read, read it again.
    pub fn more(&mut self, store: &impl Store) {
        if self.trouble.is_none() {
            self.drawn += STEP;
        }
        if self.trouble.is_some() || self.unread && self.drawn >= self.files.len() {
            self.refresh(store);
        }
    }

    pub fn press(&mut self, id: &str) {
        if let Some(file) = self.files.iter().find(|file| file.id == id) {
            self.chosen = Some(file.clone());
            self.stands = Picked::Quiet;
        }
    }

    /// Put the selected file back where it was. Where that place is taken, ask whether to keep
    /// both.
    pub fn put_back(&mut self, store: &impl Store) {
        if !matches!(self.stands, Picked::Quiet | Picked::Failed(_)) {
            return;
        }
        let Some(file) = self.chosen.clone() else {
            return;
        };
        match store.put_back(&file.id, None) {
            Ok(true) => self.lose(&file),
            // It was left because its place is taken, or because it is no longer kept, and the
            // list says which.
            Ok(false) => match still_kept(store, &file.id) {
                Ok(true) => self.stands = Picked::Taken,
                Ok(false) => {
                    self.files.retain(|f| f.id != file.id);
                    self.stands = Picked::Gone;
                }
                Err(_) => self.stands = Picked::Failed(words::NOT_PUT_BACK),
            },
            Err(answer) => self.stands = Picked::Failed(words::not_put_back(&answer)),
        }
    }

    /// Answer that with yes: put the file back beside the other, under the first second name
    /// that is free.
    pub fn keep_both(&mut self, store: &impl Store) {
        if self.stands != Picked::Taken {
            return;
        }
        let Some(file) = self.chosen.clone() else {
            return;
        };
        for n in 2..2 + TRIES {
            match store.put_back(&file.id, Some(&words::another(file.name(), n))) {
                Ok(true) => return self.lose(&file),
                Ok(false) => {}
                Err(answer) => {
                    self.stands = Picked::Failed(words::not_put_back(&answer));
                    return;
                }
            }
        }
        self.stands = Picked::Failed(words::NOT_PUT_BACK);
        self.refresh(store);
    }

    /// Ask whether to delete the selected file for good.
    pub fn ask(&mut self) {
        if matches!(self.stands, Picked::Quiet | Picked::Failed(_)) {
            self.stands = Picked::Asking;
        }
    }

    /// Answer a question with no.
    pub fn cancel(&mut self) {
        self.stands = Picked::Quiet;
    }

    /// Answer [`Self::ask`] with yes. Nothing is deleted that was not asked about.
    pub fn delete_now(&mut self, store: &impl Store) {
        if self.stands != Picked::Asking {
            return;
        }
        let Some(file) = self.chosen.clone() else {
            return;
        };
        match store.delete_now(&file.id) {
            Ok(()) => self.lose(&file),
            Err(answer) => self.stands = Picked::Failed(words::not_deleted(&answer, false)),
        }
    }

    /// Take a file that is no longer kept out of the list.
    fn lose(&mut self, file: &Kept) {
        self.files.retain(|f| f.id != file.id);
        self.chosen = None;
        self.stands = Picked::Quiet;
    }

    pub fn listings(&self) -> u64 {
        self.listings
    }

    /// Whether this app was told, when it last asked, that it may not see the list.
    pub fn is_refused(&self) -> bool {
        self.refused
    }

    /// The files that are drawn.
    pub fn rows(&self) -> &[Rc<Kept>] {
        &self.files[..self.drawn.min(self.files.len())]
    }

    pub fn body(&self) -> Body {
        match self.trouble {
            Some(why) if self.files.is_empty() => Body::Trouble(why),
            None if self.files.is_empty() && !self.unread => Body::Empty,
            _ => Body::Rows,
        }
    }

    pub fn end(&self) -> End {
        match self.trouble {
            Some(why) => End::Trouble(why),
            None if self.unread || self.drawn < self.files.len() => End::More,
            None => End::All,
        }
    }

    /// The selected file, and how it is with it.
    pub fn picked(&self) -> Option<(&Rc<Kept>, Picked)> {
        Some((self.chosen.as_ref()?, self.stands))
    }
}
