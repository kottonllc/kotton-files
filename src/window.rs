// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the window shows, and what each click does to it.

use std::rc::Rc;

use kotton_sdk::fs::Transfer;

use crate::deleted::Kept;
use crate::drives::{Dir, Drive, Waiting};
use crate::outside::{At, Standing};
use crate::words;

/// The most entries asked of the store at once, which is the most it gives.
pub const PAGE: usize = 1024;

/// The rows drawn at first, and by each `Show more`.
pub const STEP: usize = 200;

/// The most names that a new folder is tried under.
pub const NAMES: u32 = 100;

/// The person's files, as far as Files needs them. A call names the drive it is of, but
/// for the transfer and the files cut short, which are the app's.
pub trait Store {
    /// The drives, in the order Kotton gives them. One that was there when this was last asked has
    /// the [`Dir`] it had.
    fn drives(&self) -> Vec<Drive>;
    /// The person's drives that are not added on this computer, in the order Kotton gives them.
    fn available_drives(&self) -> Vec<Waiting>;
    /// The first [`PAGE`] entries of a folder, or those after one, in the order of the bytes
    /// of their names. Fewer are the last.
    fn list(&self, dir: Dir, folder: &str, after: Option<&str>) -> Result<Vec<Entry>, String>;
    /// Make an empty folder. `Err("already exists")` where a file or a folder is at the path.
    fn make_folder(&self, dir: Dir, folder: &str) -> Result<(), String>;
    /// Call the file or folder at `path` `name`, in the folder it is in. `Err("already exists")`
    /// where a file or a folder has that name.
    fn rename(&self, dir: Dir, path: &str, name: &str) -> Result<(), String>;
    fn delete(&self, dir: Dir, file: &str) -> Result<(), String>;
    /// Delete a folder and everything in it.
    fn delete_folder(&self, dir: Dir, folder: &str) -> Result<(), String>;
    /// At most `limit` of the files that were deleted and are still kept, newest first, or of
    /// those after one, by its id. Fewer are the last.
    fn deleted(&self, dir: Dir, after: Option<&str>, limit: usize) -> Result<Vec<Kept>, String>;
    /// Put a deleted file back in the folder it was in, under its own name or another, and say
    /// whether it is. It is not where that place is taken, or where it is no longer kept.
    fn put_back(&self, dir: Dir, id: &str, other_name: Option<&str>) -> Result<bool, String>;
    /// Delete a deleted file for good.
    fn delete_now(&self, dir: Dir, id: &str) -> Result<(), String>;
    /// Ask that files the person picks on their computer be copied into a folder. An answer of
    /// `Ok` says that it was asked and no more.
    fn import_into(&self, dir: Dir, folder: &str) -> Result<(), String>;
    /// Ask that copies of files be saved into a folder the person picks on their computer. An
    /// answer of `Ok` says the same.
    fn export_copy(&self, dir: Dir, files: &[String]) -> Result<(), String>;
    /// Ask that a file or a folder be copied into a folder of another drive. An answer of `Ok` says
    /// the same.
    fn copy_to(&self, what: &At, to: &At) -> Result<(), String>;
    /// Ask that it be moved there.
    fn move_to(&self, what: &At, to: &At) -> Result<(), String>;
    /// Stop the copy or the move to another drive.
    fn stop_transfer(&self) -> Result<(), String>;
    /// Ask that a file be opened in the computer's own program for its kind. An answer of `Ok` says
    /// that it was asked and no more.
    fn open_outside(&self, at: &At) -> Result<(), String>;
    /// Say that the person is done with a file open outside.
    fn close_outside(&self, at: &At) -> Result<(), String>;
    /// Ask that Kotton show its own card for making a drive. An answer of `Ok` says that it was
    /// asked and no more.
    fn ask_new_drive(&self) -> Result<(), String>;
    /// Ask that Kotton show its own card for adding one of the
    /// [`available_drives`](Self::available_drives). An answer of `Ok` says the same.
    fn ask_add_drive(&self, drive: u32) -> Result<(), String>;
    /// Ask that Kotton show its own card for a drive. An answer of `Ok` says the same.
    fn ask_drive_settings(&self, dir: Dir) -> Result<(), String>;
    /// How each file of the drive stands that was asked for since Files started.
    fn outside(&self, dir: Dir) -> Vec<Standing>;
    /// How the one transfer stands, whichever drive it is of, or `None` where none was asked for.
    /// One that is over is answered until the next is asked for.
    fn transfer(&self) -> Option<Transfer>;
    /// Whether a file Files had open outside before it started was closed by a lock, or by Kotton
    /// quitting or stopping. `true` is answered once.
    fn outside_cut_short(&self) -> bool;
}

/// One file or folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// From the top of its drive. The top itself is the empty path.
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

    /// Whether a path is this one, or beneath this folder.
    pub fn holds(&self, path: &str) -> bool {
        match path.strip_prefix(&self.path) {
            Some(rest) => rest.is_empty() || self.is_dir && rest.starts_with('/'),
            None => false,
        }
    }
}

/// How it is with the selected file, with the folder whose menu or question is up, or with the one
/// just made or renamed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Chosen {
    /// Nothing is asked or said of it.
    #[default]
    Quiet,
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

/// The folder that a path is in.
pub fn above(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(above, _)| above)
}

/// Folders first, then files, each by name.
fn sort(entries: &mut [Rc<Entry>]) {
    entries.sort_by_cached_key(|e| (!e.is_dir, e.name().to_lowercase(), e.path.clone()));
}

/// The window, open on one folder of one drive.
#[derive(Debug, Default)]
pub struct Window {
    dir: Dir,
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
    /// The selected file, the folder whose menu or question is up, or the one just made or renamed.
    chosen: Option<Rc<Entry>>,
    stands: Chosen,
}

impl Window {
    /// The window on a drive of which nothing is read.
    pub fn of(dir: Dir) -> Window {
        Window {
            dir,
            ..Window::default()
        }
    }

    /// Open the top of a drive.
    pub fn open_drive(&mut self, store: &impl Store, dir: Dir) {
        self.dir = dir;
        self.open(store, "");
    }

    /// Open `folder` of the open drive from its beginning.
    pub fn open(&mut self, store: &impl Store, folder: &str) {
        *self = Window {
            dir: self.dir,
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
            .list(self.dir, &self.folder, after)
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
        // The open folder has no row here, and its question stands.
        let is_gone = |folder: &Entry| {
            let is_row = folder.is_dir && folder.path != self.folder;
            is_row
                && !self
                    .entries
                    .iter()
                    .any(|e| e.is_dir && e.path == folder.path)
        };
        if self.chosen.as_deref().is_some_and(is_gone) {
            self.keep();
        }
        if let Some(chosen) = self.chosen.as_mut().filter(|chosen| !chosen.is_dir) {
            match self
                .entries
                .iter()
                .find(|e| e.path == chosen.path && !e.is_dir)
            {
                Some(entry) => {
                    *chosen = entry.clone();
                    if self.stands == Chosen::Gone {
                        self.stands = Chosen::Quiet;
                    }
                }
                None => self.stands = Chosen::Gone,
            }
        }
        true
    }

    /// Select a file, or open a folder.
    pub fn press(&mut self, store: &impl Store, path: &str) {
        match self.entries.iter().find(|e| e.path == path) {
            Some(entry) if entry.is_dir => self.open(store, path),
            _ => self.pick(path),
        }
    }

    /// Select a file, or take a folder up for its menu.
    pub fn pick(&mut self, path: &str) {
        if let Some(entry) = self.entries.iter().find(|e| e.path == path) {
            self.chosen = Some(entry.clone());
            self.stands = Chosen::Quiet;
        }
    }

    /// Make a folder in the open one under the first of its names that is free, read the open one as
    /// far as that, and select it. Says whether it was made.
    pub fn make_folder(&mut self, store: &impl Store) -> bool {
        let beneath = match self.folder.as_str() {
            "" => String::new(),
            folder => format!("{folder}/"),
        };
        let mut paths = (1..=NAMES).map(|n| format!("{beneath}{}", words::new_folder(n)));
        let made = paths.find_map(|path| match store.make_folder(self.dir, &path) {
            Ok(()) => Some(Some(path)),
            Err(answer) if words::taken_name(&answer) => None,
            Err(_) => Some(None),
        });
        let Some(path) = made.flatten() else {
            return false;
        };
        self.read_to(store, &path);
        true
    }

    /// Give the row at `path` another name, read the open folder as far as that, and select the row.
    /// Where it is refused nothing changes, and the answer is given.
    pub fn rename(&mut self, store: &impl Store, path: &str, name: &str) -> Result<(), String> {
        store.rename(self.dir, path, name)?;
        let to = match above(path) {
            "" => name.to_owned(),
            folder => format!("{folder}/{name}"),
        };
        // It has that name also where the folder cannot be read now.
        for entry in self.entries.iter_mut().filter(|e| e.path == path) {
            Rc::make_mut(entry).path.clone_from(&to);
        }
        self.read_to(store, &to);
        Ok(())
    }

    /// Read the open folder again, as far as what is at `path` now, draw it and select it.
    fn read_to(&mut self, store: &impl Store, path: &str) {
        if self
            .after
            .as_ref()
            .is_none_or(|after| after.as_str() < path)
        {
            self.after = Some(path.to_owned());
        }
        self.refresh(store);
        if let Some(at) = self.entries.iter().position(|e| e.path == path) {
            self.drawn = self.drawn.max(at + 1);
        }
        self.pick(path);
    }

    /// Ask whether to delete the selected file, or the folder whose menu is up.
    pub fn ask(&mut self) {
        if self.stands != Chosen::Gone {
            self.stands = Chosen::Asking;
        }
    }

    /// Ask whether to delete the open folder. The top of a drive is not asked about.
    pub fn ask_folder(&mut self) {
        if self.folder.is_empty() {
            return;
        }
        self.chosen = Some(Rc::new(Entry {
            path: self.folder.clone(),
            is_dir: true,
            size: 0,
            modified: None,
        }));
        self.stands = Chosen::Asking;
    }

    /// Answer that with no.
    pub fn keep(&mut self) {
        self.stands = Chosen::Quiet;
        self.chosen = self.chosen.take().filter(|chosen| !chosen.is_dir);
    }

    /// Answer it with yes. Nothing is deleted that was not asked about.
    pub fn delete(&mut self, store: &impl Store) {
        if self.stands != Chosen::Asking {
            return;
        }
        let Some(file) = self.chosen.clone() else {
            return;
        };
        if let Err(why) = self.remove(store, self.dir, &file) {
            self.stands = Chosen::Kept(why);
        }
    }

    /// Delete a file of a drive, or a folder and everything in it, or say why it is still there.
    /// Where the folder on show goes with it, what is shown is the one it was in.
    pub fn remove(
        &mut self,
        store: &impl Store,
        dir: Dir,
        what: &Entry,
    ) -> Result<(), &'static str> {
        let answer = if what.is_dir {
            store.delete_folder(dir, &what.path)
        } else {
            store.delete(dir, &what.path)
        };
        let gone = match answer {
            Ok(()) => false,
            Err(answer) if words::gone(&answer) => true,
            Err(answer) => return Err(words::not_deleted(&answer, what.is_dir)),
        };
        if dir != self.dir {
            return Ok(());
        }
        if what.is_dir && what.holds(&self.folder) {
            self.open(store, above(&what.path));
            return Ok(());
        }
        self.entries.retain(|e| e.path != what.path);
        if self.chosen.as_ref().is_some_and(|c| c.path == what.path) {
            if gone && !what.is_dir {
                self.stands = Chosen::Gone;
            } else {
                self.chosen = None;
                self.stands = Chosen::Quiet;
            }
        }
        Ok(())
    }

    /// Take away the row of what went to another drive. Where the folder on show went with it, what
    /// is shown is the one it was in, once that is read again.
    pub fn forget(&mut self, what: &Entry) {
        if what.is_dir && what.holds(&self.folder) {
            *self = Window {
                dir: self.dir,
                folder: above(&what.path).to_owned(),
                listings: self.listings,
                ..Window::default()
            };
            return;
        }
        self.entries.retain(|e| e.path != what.path);
        if self.chosen.as_ref().is_some_and(|c| c.path == what.path) {
            self.chosen = None;
            self.stands = Chosen::Quiet;
        }
    }

    /// The folders among the rows, and what follows them.
    pub fn folders(&self) -> (impl Iterator<Item = &Entry>, End) {
        let end = match self.end() {
            // Folders come first, so a row that is a file is after the last that was read.
            End::More if !self.unread && self.rows().last().is_some_and(|e| !e.is_dir) => End::All,
            end => end,
        };
        let rows = self.rows().iter().map(|e| &**e);
        (rows.filter(|e| e.is_dir), end)
    }

    /// The open drive.
    pub fn dir(&self) -> Dir {
        self.dir
    }

    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// Each folder on the way from the top of the drive to this one: its name and its path.
    pub fn path(&self) -> Vec<(String, String)> {
        let mut steps = Vec::new();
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

    /// What is selected, and how it is with it.
    pub fn chosen(&self) -> Option<(&Entry, Chosen)> {
        Some((self.chosen.as_deref()?, self.stands))
    }
}
