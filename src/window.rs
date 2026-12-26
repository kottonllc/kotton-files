// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the window shows, and what each click does to it.

use std::rc::Rc;

use crate::words;

/// The most entries asked of the store at once, which is the most it gives.
pub const PAGE: usize = 1024;

/// The rows drawn at first, and by each `Show more`.
pub const STEP: usize = 200;

/// The person's files, as far as Files needs them.
pub trait Store {
    /// The first [`PAGE`] entries of a folder, or those after one, in the order of the bytes
    /// of their names. Fewer are the last.
    fn list(&self, folder: &str, after: Option<&str>) -> Result<Vec<Entry>, String>;
    fn delete(&self, file: &str) -> Result<(), String>;
}

/// One file or folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// From the top of the tree. The top itself is the empty path.
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<u64>,
}

impl Entry {
    pub fn name(&self) -> &str {
        self.path
            .rsplit_once('/')
            .map_or(&self.path, |(_, name)| name)
    }
}

/// What the strip under the list says of the selected file.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Strip {
    /// Its name and size, and `Delete`.
    #[default]
    About,
    /// Whether to delete it.
    Asking,
    /// Why it could not be deleted.
    Kept(&'static str),
    /// It is no longer there, so its row is gone and there is nothing to press.
    Gone,
}

/// What is where the list goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body {
    Rows,
    Empty,
    /// Nothing of the folder could be read, and why.
    Trouble(&'static str),
}

/// What follows the last row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// Every entry is drawn.
    All,
    More,
    /// The next entries could not be read, and why.
    Trouble(&'static str),
}

/// Folders first, then files, each by name.
fn sort(entries: &mut [Rc<Entry>]) {
    entries.sort_by_cached_key(|e| (!e.is_dir, e.name().to_lowercase(), e.path.clone()));
}

/// The window, open on one folder.
#[derive(Debug, Default)]
pub struct Window {
    folder: String,
    /// What has been read of the folder: folders first, then files, each by name.
    /// Shared, so that drawing the rows again copies none of them.
    entries: Vec<Rc<Entry>>,
    /// The last entry the store gave, which the next page follows.
    after: Option<String>,
    /// Whether the store may have entries after that one.
    unread: bool,
    /// How many of `entries` are drawn, at most.
    drawn: usize,
    trouble: Option<&'static str>,
    /// Whether that is of reading again what is on show, and not of reading on.
    stale: bool,
    /// How many times the store was asked to list.
    listings: u64,
    /// The selected file.
    chosen: Option<Rc<Entry>>,
    strip: Strip,
}

impl Window {
    /// Open `folder` from its beginning.
    pub fn open(&mut self, store: &impl Store, folder: &str) {
        *self = Window {
            folder: folder.to_owned(),
            unread: true,
            listings: self.listings,
            ..Window::default()
        };
        self.more(store);
    }

    /// Draw [`STEP`] more rows, and read the next page if too few are at hand. After a page
    /// that could not be read, this is also how to try again.
    pub fn more(&mut self, store: &impl Store) {
        if self.stale {
            self.refresh(store);
            return;
        }
        if self.unread && self.drawn + STEP > self.entries.len() {
            let after = self.after.clone();
            match self.list(store, after.as_deref()) {
                Ok(page) => self.take(page),
                Err(why) => {
                    self.trouble = Some(why);
                    return;
                }
            }
        }
        self.trouble = None;
        self.drawn += STEP;
    }

    /// Put a page among the rest. An entry of it can sort before a row that is drawn, so the
    /// count grows by those and no drawn row is lost.
    fn take(&mut self, page: Vec<Entry>) {
        self.unread = page.len() >= PAGE;
        if let Some(last) = page.last() {
            self.after = Some(last.path.clone());
        }
        let last_drawn = self.rows().last().map(|e| e.path.clone());
        self.entries.extend(page.into_iter().map(Rc::new));
        sort(&mut self.entries);
        self.drawn = last_drawn
            .and_then(|path| self.entries.iter().position(|e| e.path == path))
            .map_or(0, |at| at + 1);
    }

    fn list(
        &mut self,
        store: &impl Store,
        after: Option<&str>,
    ) -> Result<Vec<Entry>, &'static str> {
        self.listings += 1;
        store
            .list(&self.folder, after)
            .map_err(|answer| words::not_listed(&answer))
    }

    /// How many times the store was asked to list, so that a click which listed the folder is
    /// not followed by listing it again.
    pub fn listings(&self) -> u64 {
        self.listings
    }

    /// Read again as much of the folder as was read, and say whether the window changed.
    ///
    /// The rows drawn stay drawn and the selection stays, where the file is still there. A
    /// selected file that is not is said to be gone. When the folder cannot be read the rows
    /// stay, and why is said under them.
    pub fn refresh(&mut self, store: &impl Store) -> bool {
        let mut entries = Vec::new();
        let mut after = None;
        let unread = loop {
            let page = match self.list(store, after.as_deref()) {
                Ok(page) => page,
                Err(why) => {
                    let said = self.trouble.replace(why);
                    self.stale = true;
                    return said != self.trouble;
                }
            };
            let full = page.len() >= PAGE;
            let first = entries.is_empty();
            if let Some(last) = page.last() {
                after = Some(last.path.clone());
            }
            entries.extend(page.into_iter().map(Rc::new));
            if !full {
                break false;
            }
            if after >= self.after {
                // A later page ends past where the reading had, and that part is left unread, so
                // that a long folder that grows is not read further each time.
                if !first {
                    entries.retain(|e: &Rc<Entry>| Some(&e.path) <= self.after.as_ref());
                    after.clone_from(&self.after);
                }
                break true;
            }
        };
        sort(&mut entries);
        self.stale = false;
        let cleared = self.trouble.take().is_some();
        if entries == self.entries && unread == self.unread && self.drawn >= STEP {
            return cleared;
        }

        let last_drawn = self.rows().last().map(|e| e.path.clone());
        self.entries = entries;
        self.after = after;
        self.unread = unread;
        self.drawn = last_drawn
            .and_then(|path| self.entries.iter().position(|e| e.path == path))
            .map_or(0, |at| at + 1)
            .max(self.drawn)
            .max(STEP);
        if let Some(chosen) = &mut self.chosen {
            match self
                .entries
                .iter()
                .find(|e| e.path == chosen.path && !e.is_dir)
            {
                Some(entry) => {
                    *chosen = entry.clone();
                    if self.strip == Strip::Gone {
                        self.strip = Strip::About;
                    }
                }
                None => self.strip = Strip::Gone,
            }
        }
        true
    }

    /// Select a file, or open a folder.
    pub fn press(&mut self, store: &impl Store, path: &str) {
        match self.entries.iter().find(|e| e.path == path) {
            Some(entry) if entry.is_dir => self.open(store, path),
            Some(entry) => {
                self.chosen = Some(entry.clone());
                self.strip = Strip::About;
            }
            None => {}
        }
    }

    /// Ask whether to delete the selected file.
    pub fn ask(&mut self) {
        if self.strip != Strip::Gone {
            self.strip = Strip::Asking;
        }
    }

    /// Answer that with no.
    pub fn keep(&mut self) {
        self.strip = Strip::About;
    }

    /// Answer it with yes. Nothing is deleted that was not asked about.
    pub fn delete(&mut self, store: &impl Store) {
        if self.strip != Strip::Asking {
            return;
        }
        let Some(file) = self.chosen.clone() else {
            return;
        };
        match store.delete(&file.path) {
            Ok(()) => {
                self.entries.retain(|e| e.path != file.path);
                self.chosen = None;
                self.strip = Strip::About;
            }
            Err(answer) if words::gone(&answer) => {
                self.entries.retain(|e| e.path != file.path);
                self.strip = Strip::Gone;
            }
            Err(answer) => self.strip = Strip::Kept(words::not_deleted(&answer)),
        }
    }

    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// Each folder on the way to this one, the top first: its name and its path.
    pub fn path(&self) -> Vec<(String, String)> {
        let mut steps = vec![(words::TOP.to_owned(), String::new())];
        let mut path = String::new();
        for name in self.folder.split('/').filter(|name| !name.is_empty()) {
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(name);
            steps.push((name.to_owned(), path.clone()));
        }
        steps
    }

    /// The entries that are drawn.
    pub fn rows(&self) -> &[Rc<Entry>] {
        &self.entries[..self.drawn.min(self.entries.len())]
    }

    pub fn body(&self) -> Body {
        match self.trouble {
            Some(why) if self.entries.is_empty() => Body::Trouble(why),
            None if self.entries.is_empty() && !self.unread => Body::Empty,
            _ => Body::Rows,
        }
    }

    pub fn end(&self) -> End {
        match self.trouble {
            Some(why) => End::Trouble(why),
            None if self.unread || self.drawn < self.entries.len() => End::More,
            None => End::All,
        }
    }

    /// The selected file, and what the strip says of it. With none there is no strip.
    pub fn strip(&self) -> Option<(&Entry, Strip)> {
        Some((self.chosen.as_deref()?, self.strip))
    }
}
