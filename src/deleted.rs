// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Trash shows, and what each click does to it.

use std::cmp::Reverse;
use std::rc::Rc;

use crate::drives::Dir;
use crate::window::{Body, End, Store, PAGE, STEP};
use crate::words;

/// The most second names tried for a file that is kept beside another.
pub const TRIES: u32 = 20;

/// A file that was deleted and is still kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The drive it was in, and what it is put back or deleted by there. Two drives can each have a
    /// file of one id.
    pub dir: Dir,
    pub id: String,
    /// Where it was, from the top of its drive.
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

    /// The folder it was in, or none for the top of its drive.
    pub fn place(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(place, _)| place)
    }

    /// What its row is known by.
    pub fn row(&self) -> String {
        self.dir.row(&self.id)
    }

    fn is(&self, other: &Kept) -> bool {
        self.dir == other.dir && self.id == other.id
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

/// Whether a deleted file is in its drive's list, read as far as it or to the end.
fn still_kept(store: &impl Store, file: &Kept) -> Result<bool, String> {
    let mut after: Option<String> = None;
    loop {
        let page = store.deleted(file.dir, after.as_deref(), PAGE)?;
        if page.iter().any(|kept| kept.id == file.id) {
            return Ok(true);
        }
        match page.last() {
            Some(last) if page.len() >= PAGE => after = Some(last.id.clone()),
            _ => return Ok(false),
        }
    }
}

/// What was read of one drive's list, newest first.
struct Part {
    dir: Dir,
    files: Vec<Rc<Kept>>,
    /// Whether the drive may have files after the last of those.
    unread: bool,
}

/// The lists as one, newest first, as far as they are read. It ends before the first file that
/// could follow one not yet read, and then says of which part the next page is needed.
fn merge(parts: &[Part]) -> (Vec<Rc<Kept>>, Option<usize>) {
    let mut taken = vec![0; parts.len()];
    let mut files = Vec::new();
    loop {
        let next = |at: usize| parts[at].files.get(taken[at]);
        let mut all = 0..parts.len();
        if let Some(waits) = all.find(|at| parts[*at].unread && next(*at).is_none()) {
            return (files, Some(waits));
        }
        let left = (0..parts.len()).filter_map(|at| Some((at, next(at)?)));
        // Of two deleted at one time the earlier drive's is first.
        let Some((at, file)) = left.min_by_key(|(_, file)| Reverse(file.deleted)) else {
            return (files, None);
        };
        files.push(file.clone());
        taken[at] += 1;
    }
}

/// The list of what was deleted in every drive, newest first.
#[derive(Debug, Default)]
pub struct Deleted {
    dirs: Vec<Dir>,
    files: Vec<Rc<Kept>>,
    /// Whether there may be files after the last of those.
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
    pub fn open(store: &impl Store, dirs: Vec<Dir>) -> Deleted {
        let mut deleted = Deleted {
            dirs,
            drawn: STEP,
            ..Deleted::default()
        };
        deleted.refresh(store);
        deleted
    }

    /// The drives are these now, for the next time the list is read.
    pub fn set_drives(&mut self, dirs: Vec<Dir>) {
        self.dirs = dirs;
    }

    /// Read the list again, as far as it reaches past the rows drawn, and say whether the screen
    /// changed. The rows drawn stay drawn, and the selection stays while its file is kept. Where a
    /// drive's list cannot be read its rows stay, and why is said under them all. One that this app
    /// may not see is left out, unless there is no other.
    pub fn refresh(&mut self, store: &impl Store) -> bool {
        self.listings += 1;
        let unread = |dir: &Dir| Part {
            dir: *dir,
            files: Vec::new(),
            unread: true,
        };
        let mut parts: Vec<Part> = self.dirs.iter().map(unread).collect();
        let mut trouble = None;
        let mut refusals = Vec::new();
        let (files, waits) = loop {
            let (files, waits) = merge(&parts);
            let Some(at) = waits.filter(|_| files.len() <= self.drawn) else {
                break (files, waits.is_some());
            };
            let part = &mut parts[at];
            let after = part.files.last().map(|file| file.id.clone());
            match store.deleted(part.dir, after.as_deref(), PAGE) {
                Ok(page) => {
                    part.unread = page.len() >= PAGE;
                    part.files.extend(page.into_iter().map(Rc::new));
                }
                Err(answer) => {
                    let why = words::deleted_not_listed(&answer);
                    part.unread = false;
                    if words::refused(&answer) {
                        refusals.push(why);
                        part.files.clear();
                    } else {
                        trouble = Some(why);
                        let was = self.files.iter().filter(|file| file.dir == part.dir);
                        part.files = was.cloned().collect();
                    }
                }
            }
        };
        self.refused = !self.dirs.is_empty() && refusals.len() == self.dirs.len();
        if self.refused {
            let why = refusals.pop();
            return std::mem::replace(&mut self.trouble, why) != why;
        }
        let unread = waits || trouble.is_some() && self.unread;
        let is_said = std::mem::replace(&mut self.trouble, trouble) != trouble;
        if files == self.files && unread == self.unread {
            return is_said;
        }
        self.files = files;
        self.unread = unread;
        if let Some(chosen) = &self.chosen {
            if self.files.iter().any(|file| file.is(chosen)) {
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

    /// Select a file by its row.
    pub fn press(&mut self, row: &str) {
        if let Some(file) = self.files.iter().find(|file| file.row() == row) {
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
        match store.put_back(file.dir, &file.id, None) {
            Ok(true) => self.lose(&file),
            // It was left because its place is taken, or because it is no longer kept, and the
            // list says which.
            Ok(false) => match still_kept(store, &file) {
                Ok(true) => self.stands = Picked::Taken,
                Ok(false) => {
                    self.files.retain(|f| !f.is(&file));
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
            match store.put_back(file.dir, &file.id, Some(&words::another(file.name(), n))) {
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
        match store.delete_now(file.dir, &file.id) {
            Ok(()) => self.lose(&file),
            Err(answer) => self.stands = Picked::Failed(words::not_deleted(&answer, false)),
        }
    }

    /// Take a file that is no longer kept out of the list.
    fn lose(&mut self, file: &Kept) {
        self.files.retain(|f| !f.is(file));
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
