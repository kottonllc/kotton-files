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

/// The kinds of file Kotton opens in another program, by the end of the name. The list is Kotton's,
/// `OUTSIDE_KINDS` with `is_opened_outside` in its `core/wire/src/runner.rs`, copied here since the
/// kit does not give it. Kotton still decides: this only chooses what Files offers, and where Kotton
/// refuses a kind named here, that is said.
const KINDS: &[&str] = &[
    "pdf", "txt", "md", "rtf", "csv", "docx", "xlsx", "pptx", //
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "avif", //
    "mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "aif", "aiff", //
    "mp4", "m4v", "mov", "mkv", "webm", "avi", "mpg", "mpeg",
];

/// Whether the file at `path` is of one of those [`KINDS`], in any case. A name with no end after a
/// stem, `.pdf` among them, is of none.
pub fn is_opened_outside(path: &str) -> bool {
    words::last(path)
        .rsplit_once('.')
        .is_some_and(|(stem, end)| {
            !stem.is_empty() && KINDS.iter().any(|kind| kind.eq_ignore_ascii_case(end))
        })
}

/// Whether a file that stands so is open in another program, also while a save of it comes in.
pub fn is_open(state: OutsideState) -> bool {
    matches!(state, OutsideState::Open | OutsideState::Saving)
}

fn is_asking(state: OutsideState) -> bool {
    state == OutsideState::Asking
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

/// What the person said yes to deleting, once the files that were open in it have ended.
#[derive(Debug)]
struct Pending {
    what: Entry,
    /// Those files, as each stood when the person said so.
    files: Vec<Standing>,
}

/// Whether what the person said yes to is deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// It is: nothing in it is open.
    All,
    /// Not yet: Kotton was asked to end what is open in it.
    NotYet,
    /// It is not, and why is told.
    No,
}

/// What came of asking how something stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Heard {
    Nothing,
    /// It stands otherwise, and the person's files are as they were.
    News,
    /// It stands otherwise, and may have changed the person's files.
    Files,
}

impl Standing {
    /// Whether the person's files may have changed since the file stood as `before`: a save came
    /// back, or the open ended, which brings the last one.
    fn changed_files(&self, before: Option<&Standing>) -> bool {
        let of = |file: &Standing| {
            let is_over = matches!(file.state, OutsideState::Closed | OutsideState::NotRemoved);
            (file.saves, file.kept_before, file.beside.clone(), is_over)
        };
        of(self) != before.map_or_else(Default::default, of)
    }
}

#[derive(Debug, Default)]
pub struct Outside {
    files: Vec<Standing>,
    /// The file asked for last. The ask leaves with the answer to the click, so until Kotton says
    /// that something changed, what it answers of this file is how an ask before stood.
    asked: Option<At>,
    /// Every file this start asked for. Kotton tells only the start that asked when one changes.
    ours: Vec<At>,
    /// The one delete that waits for files to end.
    pending: Option<Pending>,
    /// What the person is told, until their next click.
    told: Vec<Line>,
}

impl Outside {
    /// Ask that a file be opened. Kotton asks the person, and what comes of it is told. A delete
    /// that waits for this file, or for its folder, is not made.
    pub fn open(&mut self, store: &impl Store, at: At) {
        match store.open_outside(&at) {
            Ok(()) => {
                if let Some(ended) = self.pending.take_if(|p| p.what.holds(&at.path)) {
                    let what = ended.what;
                    self.tell(&what.path, words::not_ended(what.is_dir));
                }
                self.ours.push(at.clone());
                self.asked = Some(at);
            }
            Err(answer) => {
                self.tell(&at.path, words::not_opened(&answer));
            }
        }
    }

    /// Whether a click has to ask how the files stand, since Kotton may never say it: a delete
    /// waits, or a file is open that Files asked for before it was last started.
    pub fn is_untold(&self) -> bool {
        let is_out = |state| is_open(state) || is_asking(state);
        let mut files = self.files.iter();
        self.pending.is_some() || files.any(|f| is_out(f.state) && !self.ours.contains(&f.at))
    }

    /// Whether this file was asked for last, and Kotton has said nothing of it yet.
    pub fn is_asked(&self, at: &At) -> bool {
        self.asked.as_ref() == Some(at)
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
        stands: fn(OutsideState) -> bool,
    ) -> impl Iterator<Item = &'a Standing> {
        let files = self.files.iter();
        files.filter(move |file| stands(file.state) && what.holds(&file.at.path))
    }

    /// Whether what is to be deleted is open in another program, or holds a file that is.
    pub fn is_open(&self, what: &Entry) -> bool {
        self.within(what, is_open).next().is_some()
    }

    /// Whether it cannot be deleted now: another delete waits, or the person is being asked about it
    /// or about a file in it. If so, that is told.
    pub fn is_held(&mut self, what: &Entry) -> bool {
        let asking = self.within(what, is_asking).next();
        let (path, why) = match asking.map(|file| file.at.path.clone()) {
            _ if self.pending.is_some() => (what.path.clone(), words::FIRST_DELETE),
            Some(path) => (path, words::ANSWER_FIRST),
            None => return false,
        };
        self.tell(&path, why);
        true
    }

    /// End what is open in something the person said yes to deleting, as Done editing does.
    pub fn end(&mut self, store: &impl Store, what: &Entry) -> Ended {
        if self.is_held(what) {
            return Ended::No;
        }
        let files: Vec<Standing> = self.within(what, is_open).cloned().collect();
        if files.is_empty() {
            return Ended::All;
        }
        if files.iter().any(|f| store.close_outside(&f.at).is_err()) {
            self.tell(&what.path, words::not_ended(what.is_dir));
            return Ended::No;
        }
        let what = what.clone();
        self.pending = Some(Pending { what, files });
        Ended::NotYet
    }

    /// The delete that waited, once it waits no more, and whether to make it: only where every file
    /// is seen to be closed, with no trouble and no edit kept under another name. Where one is
    /// anything else but open as it was, nothing is deleted, then or later, and that is told.
    pub fn ended(&mut self) -> Option<(Entry, bool)> {
        let Pending { what, files } = self.pending.as_ref()?;
        let mut waits = false;
        let mut is_clean = self.within(what, is_asking).next().is_none();
        for before in files {
            let now = self.files.iter().find(|file| file.at == before.at);
            match now {
                Some(now) if now.beside.is_some() => is_clean = false,
                Some(now) if now.state == OutsideState::Closed => is_clean &= now.trouble.is_none(),
                Some(now) if is_open(now.state) => {
                    waits = true;
                    is_clean &= now.trouble.is_none() || now.trouble == before.trouble;
                }
                _ => is_clean = false,
            }
        }
        // One opened since is not among those the person was told of.
        let is_asked = |file: &Standing| files.iter().any(|before| before.at == file.at);
        is_clean &= self.within(what, is_open).all(is_asked);
        if waits && is_clean {
            return None;
        }
        let what = self.pending.take()?.what;
        if !is_clean {
            self.tell(&what.path, words::not_ended(what.is_dir));
        }
        Some((what, is_clean))
    }

    /// Kotton said that something changed, so what it answers now is of the last ask too.
    pub fn changed(&mut self) {
        self.asked = None;
    }

    /// Ask how the files stand, and say what that changed. Each thing is said once: a
    /// first save, the other name an edit was saved under, a trouble, and the end.
    pub fn hear(&mut self, store: &impl Store) -> Heard {
        let mut files = store.outside();
        files.retain(|file| Some(&file.at) != self.asked.as_ref());
        if files == self.files {
            return Heard::Nothing;
        }
        let mut heard = Heard::News;
        for file in &files {
            let before = self.files.iter().find(|before| before.at == file.at);
            if file.changed_files(before) {
                heard = Heard::Files;
            }
            let name = words::last(&file.at.path);
            let mut news = Vec::new();
            if file.kept_before && !before.is_some_and(|before| before.kept_before) {
                news.push(words::SAVED);
            }
            let was_open = before.is_some_and(|before| is_open(before.state));
            let over = matches!(file.state, OutsideState::Closed | OutsideState::NotRemoved);
            // Of one that is being deleted the question has said so.
            let pending = self.pending.iter().flat_map(|pending| &pending.files);
            let is_ending = pending.into_iter().any(|ending| ending.at == file.at);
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
        heard
    }

    /// Ask whether a file that was open before Files started was cut short, and tell it if so. The
    /// line names no file, since Kotton names none. To be asked once, at the start.
    pub fn hear_cut_short(&mut self, store: &impl Store) -> bool {
        let cut_short = store.outside_cut_short();
        if cut_short {
            self.told
                .push(words::trouble("", words::CUT_SHORT.to_owned()));
        }
        cut_short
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
            .filter(|file| is_open(file.state))
            .map(|file| &file.at)
            .collect();
        open.sort_by_key(|at| (words::last(&at.path).to_lowercase(), &at.path));
        open
    }
}
