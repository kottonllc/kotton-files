// SPDX-License-Identifier: AGPL-3.0-or-later
//! The files open in another program of the computer's, as Kotton says each stands.

use kotton_sdk::fs::OutsideState;

use crate::window::{Entry, Store};
use crate::words::{self, Line};

/// A directory Files was given. It has one, the person's whole tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Root,
}

/// Where a file is: the directory, and its path beneath that. Two directories can each have a file
/// of one path, so a path alone names none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At {
    pub dir: Dir,
    pub path: String,
}

/// How one file stands that was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub at: At,
    pub state: OutsideState,
    /// How many saves were brought back.
    pub saves: u32,
    /// Whether the version from before is in Trash.
    pub kept_before: bool,
    /// The name its edit was saved under, where the file had changed here meanwhile.
    pub beside: Option<String>,
    /// Why it was not opened, or why its last save did not come back, in words to show.
    pub trouble: Option<String>,
}

impl Standing {
    /// Whether the file is closed and its last save is not here, from how it stood `before` it was
    /// ended. A trouble that says an edit was kept under another name is none.
    fn lost_a_save(&self, before: &Standing) -> bool {
        let is_kept = self.beside.is_some()
            && (self.beside != before.beside || self.trouble == before.trouble);
        self.state == OutsideState::Closed && self.trouble.is_some() && !is_kept
    }
}

/// How it went to end the files that are open in what is to be deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// None of them is open, and each last save came back.
    All,
    /// Kotton is ending some.
    NotYet,
    /// It is not to be deleted now, and why is told.
    No,
}

#[derive(Debug, Default)]
pub struct Outside {
    files: Vec<Standing>,
    /// The file asked for last. The ask leaves with the answer to the click, so until Kotton says
    /// that something changed, what it answers of this file is how an ask before stood.
    asked: Option<At>,
    /// The files Kotton was asked to end so that they can be deleted, as each stood then.
    ending: Vec<Standing>,
    /// What the person is told, until their next click.
    told: Vec<Line>,
}

impl Outside {
    /// Ask that a file be opened. Kotton asks the person, and what comes of it is told.
    pub fn open(&mut self, store: &impl Store, at: At) {
        match store.open_outside(&at) {
            Ok(()) => self.asked = Some(at),
            Err(answer) => {
                self.tell(&at.path, words::not_opened(&answer));
            }
        }
    }

    /// Say that the person is done with a file.
    pub fn close(&mut self, store: &impl Store, at: &At) {
        if let Err(answer) = store.close_outside(at) {
            self.tell(&at.path, words::not_closed(&answer));
        }
    }

    /// Tell why something was not done with a file.
    pub fn tell(&mut self, path: &str, why: &str) {
        let line = words::trouble(words::last(path), why.to_owned());
        self.told.push(line.of(path));
    }

    /// The files that stand so in what is to be deleted.
    fn within<'a>(
        &'a self,
        what: &'a Entry,
        state: OutsideState,
    ) -> impl Iterator<Item = &'a Standing> {
        let files = self.files.iter();
        files.filter(move |file| file.state == state && what.holds(&file.at.path))
    }

    /// Whether what is to be deleted is open in another program, or holds a file that is.
    pub fn is_open(&self, what: &Entry) -> bool {
        self.within(what, OutsideState::Open).next().is_some()
    }

    /// Whether the person is being asked about it, or about a file in it. If so, that is told.
    pub fn is_asking(&mut self, what: &Entry) -> bool {
        let asking = self.within(what, OutsideState::Asking).next();
        let Some(path) = asking.map(|file| file.at.path.clone()) else {
            return false;
        };
        self.tell(&path, words::ANSWER_FIRST);
        true
    }

    /// End what is open in something that is to be deleted, as Done editing does, and say how far
    /// that is. Asked again each time Kotton says that something changed.
    pub fn end(&mut self, store: &impl Store, what: &Entry) -> Ended {
        let ended = self.ends(store, what);
        if ended != Ended::NotYet {
            self.ending.retain(|file| !what.holds(&file.at.path));
        }
        ended
    }

    fn ends(&mut self, store: &impl Store, what: &Entry) -> Ended {
        if self.is_asking(what) {
            return Ended::No;
        }
        let open = self.within(what, OutsideState::Open).cloned();
        let mut open: Vec<Standing> = open.collect();
        open.retain(|file| !self.ending.iter().any(|before| before.at == file.at));
        let asks = !open.is_empty();
        for file in open {
            match store.close_outside(&file.at) {
                Err(answer) if !words::not_open(&answer) => {
                    self.tell(&file.at.path, words::NOT_ENDED);
                    return Ended::No;
                }
                _ => self.ending.push(file),
            }
        }
        if asks {
            self.hear(store);
        }
        if self.is_open(what) {
            return Ended::NotYet;
        }
        let lost = self.ending.iter().find(|before| {
            let after = self.files.iter().find(|file| file.at == before.at);
            what.holds(&before.at.path) && after.is_some_and(|after| after.lost_a_save(before))
        });
        if let Some(path) = lost.map(|file| file.at.path.clone()) {
            self.tell(&path, words::NOT_ENDED);
            return Ended::No;
        }
        Ended::All
    }

    /// Kotton said that something changed, so what it answers now is of the last ask too.
    pub fn changed(&mut self) {
        self.asked = None;
    }

    /// Ask how the files stand, and say whether that is news. Each thing is said once: a
    /// first save, the other name an edit was saved under, a trouble, and the end.
    pub fn hear(&mut self, store: &impl Store) -> bool {
        let mut files = store.outside();
        files.retain(|file| Some(&file.at) != self.asked.as_ref());
        if files == self.files {
            return false;
        }
        for file in &files {
            let before = self.files.iter().find(|before| before.at == file.at);
            let name = words::last(&file.at.path);
            let mut news = Vec::new();
            if file.kept_before && !before.is_some_and(|before| before.kept_before) {
                news.push(words::SAVED);
            }
            let was_open = before.is_some_and(|before| before.state == OutsideState::Open);
            let over = matches!(file.state, OutsideState::Closed | OutsideState::NotRemoved);
            // Of one that is being deleted the question has said so.
            let is_ending = self.ending.iter().any(|ending| ending.at == file.at);
            if was_open && over && !is_ending {
                news.push(words::DONE);
            }
            if !news.is_empty() {
                let line = words::news(name, news.join(" "));
                self.told.push(line.of(&file.at.path));
            }
            if let Some(beside) = &file.beside {
                if before.is_none_or(|before| before.beside != file.beside) {
                    let line = words::beside(name, words::last(beside));
                    self.told.push(line.of(&file.at.path));
                }
            }
            if let Some(why) = &file.trouble {
                if before.is_none_or(|before| before.trouble != file.trouble) {
                    self.told
                        .push(words::trouble(name, why.clone()).of(&file.at.path));
                }
            }
        }
        self.files = files;
        true
    }

    /// Take away what was told, which the next click does.
    pub fn put_away(&mut self) {
        self.told.clear();
    }

    pub fn told(&self) -> &[Line] {
        &self.told
    }

    /// How a file stands, or `None` where it was not asked for.
    pub fn state(&self, at: &At) -> Option<OutsideState> {
        let file = self.files.iter().find(|file| file.at == *at)?;
        Some(file.state)
    }

    /// Where each file that is open is, by its name.
    pub fn open_now(&self) -> Vec<&At> {
        let open = self.files.iter();
        let mut open: Vec<&At> = open
            .filter(|file| file.state == OutsideState::Open)
            .map(|file| &file.at)
            .collect();
        open.sort_by_key(|at| (words::last(&at.path).to_lowercase(), &at.path));
        open
    }
}
