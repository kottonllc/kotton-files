// SPDX-License-Identifier: AGPL-3.0-or-later
//! The files open in another program of the computer's, as Kotton says each stands.

use kotton_sdk::fs::OutsideState;

use crate::window::Store;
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

#[derive(Debug, Default)]
pub struct Outside {
    files: Vec<Standing>,
    /// The file asked for last. The ask leaves with the answer to the click, so until Kotton says
    /// that something changed, what it answers of this file is how an ask before stood.
    asked: Option<At>,
    /// What the person is told, until their next click.
    told: Vec<Line>,
}

impl Outside {
    /// Ask that a file be opened. Kotton asks the person, and what comes of it is told.
    pub fn open(&mut self, store: &impl Store, at: At) {
        match store.open_outside(&at) {
            Ok(()) => self.asked = Some(at),
            Err(answer) => {
                let why = words::not_opened(&answer).to_owned();
                self.told.push(words::trouble("", why));
            }
        }
    }

    /// Say that the person is done with a file.
    pub fn close(&mut self, store: &impl Store, at: &At) {
        if let Err(answer) = store.close_outside(at) {
            let why = words::not_closed(&answer).to_owned();
            self.told.push(words::trouble("", why));
        }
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
            if was_open && over {
                news.push(words::DONE);
            }
            if !news.is_empty() {
                self.told.push(words::news(name, news.join(" ")));
            }
            if let Some(beside) = &file.beside {
                if before.is_none_or(|before| before.beside != file.beside) {
                    self.told.push(words::beside(name, words::last(beside)));
                }
            }
            if let Some(why) = &file.trouble {
                if before.is_none_or(|before| before.trouble != file.trouble) {
                    self.told.push(words::trouble(name, why.clone()));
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

    /// Whether a file stays where it is for now, since it is open in another program or the person
    /// is being asked about it. If so, that is said.
    pub fn keeps(&mut self, at: &At) -> bool {
        let why = self.state(at).map_or("", words::not_deleted_yet);
        if !why.is_empty() {
            self.told.push(words::trouble("", why.to_owned()));
        }
        !why.is_empty()
    }
}
