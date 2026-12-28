// SPDX-License-Identifier: AGPL-3.0-or-later
//! The whole window: the sidebar, and beside it a folder or Trash.

use std::time::{Duration, Instant};

use kotton_sdk::fs::{OutsideState, Transfer, TransferDirection, TransferState};

use crate::choices::{self, Choice, Does, WAIT};
use crate::deleted::{Deleted, Picked};
use crate::outside::{is_open, is_opened_outside, At, Dir, Ended, Heard, Outside};
use crate::window::{Chosen, Store, Window};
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

/// How soon after a click on a row another on the same one makes a double click.
pub const TWICE: Duration = Duration::from_millis(500);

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

/// What a click elsewhere takes away. There is one at a time.
#[derive(Clone, Debug, PartialEq)]
pub enum Up {
    /// The menu of a row, by its path or its deleted file's id, and how far down the window the
    /// pointer was, in logical pixels.
    Menu(String, f64),
    /// The list of the files open in another program.
    Open,
}

/// A question in the middle of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub asks: String,
    /// What comes of a yes.
    pub says: &'static str,
    pub answers: Vec<Choice>,
}

/// What is said at the bottom of the window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foot {
    /// Each line, and whether it offers Done editing for the file it is about.
    pub lines: Vec<(Line, bool)>,
    /// Where each file open in another program is, where there is more than one.
    pub open: Vec<String>,
}

impl Foot {
    /// How many strips that is, the one that counts the open files among them.
    pub fn strips(&self) -> u32 {
        self.lines.len() as u32 + u32::from(!self.open.is_empty())
    }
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
    /// Whether the last ask about that failed, and said neither.
    unsure: bool,
    /// What the listings of each Trash that was left add up to.
    left: u64,
    /// When the last question was asked.
    asked: Option<Instant>,
    /// What is said of a transfer.
    line: Option<Line>,
    /// Whether files are being copied.
    copying: bool,
    over: Over,
    /// The files open in another program.
    outside: Outside,
    up: Option<Up>,
    /// The row that the last click was on, by its path, and when that was.
    clicked: Option<(String, Instant)>,
}

impl Screen {
    pub fn go(&mut self, store: &impl Store, to: &Go) {
        self.put_away();
        if self.unsure {
            self.ask_deleted(store);
        }
        self.show(store, to);
    }

    fn show(&mut self, store: &impl Store, to: &Go) {
        self.left += self.deleted.take().map_or(0, |deleted| deleted.listings());
        match to {
            Go::Folder(folder) => self.window.open(store, folder),
            Go::Deleted => self.deleted = Some(Deleted::open(store)),
        }
        self.settle(store);
    }

    /// Take what the sidebar shows from what the window has just read, and leave Trash where this
    /// app may no longer see it. Says whether any of it changed.
    fn settle(&mut self, store: &impl Store) -> bool {
        if self.deleted.as_ref().is_some_and(Deleted::is_refused) {
            self.sees_deleted = false;
            self.show(store, &Go::Folder(String::new()));
            return true;
        }
        // What is behind Trash is as it was when the person went there.
        if self.deleted.is_some() {
            return false;
        }
        let was = self.places;
        for (place, is_there) in PLACES.into_iter().zip(&mut self.places) {
            *is_there = self.window.top_has(place).unwrap_or(*is_there);
        }
        self.places != was
    }

    /// Ask whether this app may see what was deleted.
    fn ask_deleted(&mut self, store: &impl Store) {
        let answer = store.deleted(None, 1);
        let is_refused = matches!(&answer, Err(why) if words::refused(why));
        // That it could not be asked now says nothing of whether it may be.
        self.unsure = answer.is_err() && !is_refused;
        if !self.unsure {
            self.sees_deleted = !is_refused;
        }
    }

    /// A click on a row: what [`press`](Self::press) does, and on the same file twice within
    /// [`TWICE`] what Open externally… in its menu does. The second click on a folder, which has
    /// opened by then, does nothing to the row that is there now. The `clock` is read again after
    /// the press, so that a slow listing takes none of that time.
    pub fn click(&mut self, store: &impl Store, row: &str, clock: impl Fn() -> Instant) {
        let now = clock();
        let is_soon = |(_, at): &&(String, Instant)| now.duration_since(*at) < TWICE;
        let last = self.clicked.as_ref().filter(is_soon).map(|(on, _)| on);
        if last.is_some_and(|on| on == self.window.folder()) {
            return;
        }
        let is_twice = last.is_some_and(|on| on == row);
        self.press(store, row);
        if !is_twice {
            self.clicked = Some((row.to_owned(), clock()));
        } else if !self.outside.is_asked(&at(row)) {
            self.act_outside(store, Does::OpenOutside);
        }
    }

    /// Select a row by its path, or a deleted file by its id, or open a folder.
    pub fn press(&mut self, store: &impl Store, row: &str) {
        self.put_away();
        match &mut self.deleted {
            Some(deleted) => deleted.press(row),
            None => self.window.press(store, row),
        }
        self.settle(store);
    }

    /// Open the menu of a row, by its path or its deleted file's id, and select the file it is of.
    /// `y` is how far down the window the pointer was.
    pub fn menu(&mut self, row: &str, y: f64) {
        self.put_away();
        match &mut self.deleted {
            Some(deleted) => deleted.press(row),
            None => self.window.pick(row),
        }
        self.up = Some(Up::Menu(row.to_owned(), y));
        self.take_down();
    }

    /// Show the list of the files open in another program.
    pub fn show_open(&mut self) {
        self.put_away();
        self.up = Some(Up::Open);
    }

    pub fn up(&self) -> Option<&Up> {
        self.up.as_ref()
    }

    /// How far down the pointer was when the menu of this row was opened, while it is up.
    pub fn menu_of(&self, row: &str) -> Option<f64> {
        match &self.up {
            Some(Up::Menu(of, y)) if of == row => Some(*y),
            _ => None,
        }
    }

    /// What the menu that is up offers.
    pub fn offers(&self) -> Vec<Choice> {
        match self.window.chosen() {
            _ if self.deleted.is_some() => choices::deleted(),
            Some((entry, _)) if entry.is_dir => choices::folder(),
            Some((entry, _)) => choices::file(
                self.exports(),
                self.stands_outside(&entry.path),
                is_opened_outside(&entry.path),
            ),
            None => Vec::new(),
        }
    }

    /// Take away the menu or the list that is up, which a click elsewhere does.
    pub fn close(&mut self) {
        // A folder is taken up for its menu alone.
        if self.up.take().is_some() && self.window.chosen().is_some_and(|(e, _)| e.is_dir) {
            self.window.keep();
        }
    }

    /// Escape answers a question with no, or takes away what is up. Says whether there was either.
    pub fn escape(&mut self) -> bool {
        if self.question().is_some() {
            self.cancel();
            return true;
        }
        let was_up = self.up.is_some();
        self.close();
        was_up
    }

    fn cancel(&mut self) {
        match &mut self.deleted {
            Some(deleted) => deleted.cancel(),
            None => self.window.keep(),
        }
    }

    /// The question that is up. While there is one, nothing under it can be pressed.
    pub fn question(&self) -> Option<Question> {
        let ((asks, says), answers) = match &self.deleted {
            Some(deleted) => match deleted.picked()? {
                (file, Picked::Asking) => (words::delete_now(file.name()), choices::delete()),
                (file, Picked::Taken) => (words::taken(file), choices::keep_both()),
                _ => return None,
            },
            None => match self.window.chosen()? {
                (entry, Chosen::Asking) => {
                    let open = self.outside.is_open(entry);
                    let words = words::delete(entry.name(), entry.is_dir, open);
                    (words, choices::delete())
                }
                _ => return None,
            },
        };
        Some(Question {
            asks,
            says,
            answers,
        })
    }

    /// Ask whether a file open before Files started was cut short, tell it if so, and say whether
    /// it was. Once in a run.
    pub fn hear_cut_short(&mut self, store: &impl Store) -> bool {
        self.outside.hear_cut_short(store)
    }

    /// Say that the person is done with a file, from the bottom of the window.
    pub fn done(&mut self, store: &impl Store, path: &str) {
        self.put_away();
        self.outside.close(store, &at(path));
    }

    /// What is said at the bottom of the window: how a transfer stands, what is told of files, and
    /// which are open in another program. Where one is, the last line about it stands in place of
    /// saying so.
    pub fn foot(&self) -> Foot {
        let told = self.line.iter().chain(self.outside.told()).cloned();
        let mut lines: Vec<(Line, bool)> = told.map(|line| (line, false)).collect();
        if let Some(line) = self.of_chosen() {
            // That its copy is held is told once in Kotton's words too.
            let is_told = |(told, _): &(Line, bool)| told.of == line.of;
            if line.problem || !lines.iter().any(is_told) {
                lines.push((line, false));
            }
        }
        let open = self.outside.open_now();
        let mut open: Vec<String> = open.into_iter().map(|at| at.path.clone()).collect();
        if let [path] = open.as_slice() {
            let about = |(line, _): &&mut (Line, bool)| line.of.as_ref() == Some(path);
            match lines.iter_mut().rev().find(about) {
                Some((_, done)) => *done = true,
                None => {
                    let line = words::news(words::last(path), words::IS_OPEN.to_owned());
                    lines.push((line.of(path), true));
                }
            }
            open.clear();
        }
        Foot { lines, open }
    }

    /// What is said of the selected file for as long as it is selected: why it was not deleted or
    /// put back, that it is gone, or that a program held its copy.
    fn of_chosen(&self) -> Option<Line> {
        let (path, why) = match &self.deleted {
            Some(deleted) => match deleted.picked()? {
                (file, Picked::Failed(why)) => (&file.path, why),
                (file, Picked::Gone) => (&file.path, words::GONE),
                _ => return None,
            },
            None => match self.window.chosen()? {
                (entry, Chosen::Kept(why)) => (&entry.path, why),
                (entry, Chosen::Gone) => (&entry.path, words::GONE),
                (entry, _) => {
                    let state = self.stands_outside(&entry.path)?;
                    let name = entry.name();
                    let held = || words::news(name, words::HELD.to_owned()).of(&entry.path);
                    return (state == OutsideState::NotRemoved).then(held);
                }
            },
        };
        Some(words::trouble(words::last(path), why.to_owned()).of(path))
    }

    /// Draw more rows of the list, or try again to read it.
    pub fn more(&mut self, store: &impl Store) {
        self.put_away();
        match &mut self.deleted {
            Some(deleted) => deleted.more(store),
            None => self.window.more(store),
        }
        self.settle(store);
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
        match (&mut self.deleted, does) {
            (Some(deleted), Does::Ask) => deleted.ask(),
            (Some(deleted), Does::Delete) => deleted.delete_now(store),
            (Some(_), Does::PutBack | Does::KeepBoth) => self.put_back(store, does),
            (Some(deleted), Does::Cancel) => deleted.cancel(),
            (None, Does::Import) => self.ask_transfer(store, TransferDirection::BringingIn),
            (None, Does::Export) => self.ask_transfer(store, TransferDirection::SavingOut),
            (None, Does::OpenOutside | Does::CloseOutside) => self.act_outside(store, does),
            (None, Does::Ask) => {
                self.window.ask();
                self.keep_if_held();
            }
            (None, Does::AskFolder) => {
                self.window.ask_folder();
                self.keep_if_held();
            }
            (None, Does::Delete) => self.delete(store),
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
        self.settle(store);
        if does.asks() {
            self.asked = Some(clock());
        }
    }

    /// Put the selected file back. The folder at the top that it went to is there again.
    fn put_back(&mut self, store: &impl Store, does: Does) {
        let Some(deleted) = &mut self.deleted else {
            return;
        };
        let Some(file) = deleted.picked().map(|(file, _)| file.clone()) else {
            return;
        };
        match does {
            Does::KeepBoth => deleted.keep_both(store),
            _ => deleted.put_back(store),
        }
        let top = file.path.split_once('/').map(|(top, _)| top);
        let place = PLACES.iter().position(|place| Some(*place) == top);
        if let (None, Some(place)) = (deleted.picked(), place) {
            self.places[place] = true;
        }
    }

    /// Ask for files to be brought into the open folder, or for a copy of the selected file. One
    /// transfer is at a time, and beside one that is not over nothing is asked.
    fn ask_transfer(&mut self, store: &impl Store, way: TransferDirection) {
        let now = store.transfer();
        let is_over = |now: &Transfer| matches!(now.state, TransferState::Over(_));
        let is_free = now.as_ref().is_none_or(is_over);
        // An import that ended before Kotton's word of it is heard here, and the word is no news.
        if self.hear(now) == Heard::Files {
            self.read_again(store);
        }
        if !is_free {
            return;
        }
        let asked = match way {
            TransferDirection::BringingIn => store.import_into(self.window.folder()),
            TransferDirection::SavingOut => match self.window.chosen() {
                Some((file, Chosen::Quiet | Chosen::Kept(_))) if !file.is_dir => {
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

    /// Take the question away again where it cannot be deleted now.
    fn keep_if_held(&mut self) {
        let held = match self.window.chosen() {
            Some((what, Chosen::Asking)) => self.outside.is_held(what),
            _ => false,
        };
        if held {
            self.window.keep();
        }
    }

    /// Delete what was asked about, once nothing in it is open in another program.
    fn delete(&mut self, store: &impl Store) {
        let Some((what, Chosen::Asking)) = self.window.chosen() else {
            return;
        };
        let what = what.clone();
        match self.outside.end(store, &what) {
            Ended::All => self.window.delete(store),
            Ended::NotYet | Ended::No => self.window.keep(),
        }
    }

    /// Make the delete that waited for files to end, if they did as they should. Says whether it
    /// waits no more.
    fn delete_ended(&mut self, store: &impl Store) -> bool {
        let Some((what, is_deleted)) = self.outside.ended() else {
            return false;
        };
        if is_deleted {
            match self.window.remove(store, &what) {
                Ok(()) => {
                    let place = PLACES.iter().position(|place| *place == what.path);
                    place.into_iter().for_each(|at| self.places[at] = false);
                }
                Err(why) => self.outside.tell(&what.path, why),
            }
        }
        true
    }

    /// Ask that the selected file be opened in another program, or say that the person is done with
    /// it there, whichever its menu offers. Of a kind that is not opened there, an ask, which only a
    /// double click makes, is answered here.
    fn act_outside(&mut self, store: &impl Store, does: Does) {
        let Some((file, Chosen::Quiet | Chosen::Kept(_))) = self.window.chosen() else {
            return;
        };
        let at = at(&file.path);
        if !self.offers().iter().any(|item| item.does == does) {
            let stands = self.stands_outside(&at.path);
            let is_out = stands.is_some_and(|s| is_open(s) || s == OutsideState::Asking);
            if does == Does::OpenOutside && !is_out && !is_opened_outside(&at.path) {
                self.outside.tell(&at.path, words::KIND_REFUSED);
            }
            return;
        }
        match does {
            Does::CloseOutside => self.outside.close(store, &at),
            _ => self.outside.open(store, at),
        }
    }

    /// Take in how the transfer stands, and say what that changed. One that brings files in
    /// changes the person's, and is listed once, when it is over.
    fn hear(&mut self, now: Option<Transfer>) -> Heard {
        let brings = now.as_ref().is_some_and(|transfer| {
            let some = match &transfer.state {
                TransferState::Choosing | TransferState::Running(_) => false,
                TransferState::Over(end) => end.copied > 0 || end.cut_short,
            };
            some && transfer.direction == TransferDirection::BringingIn
        });
        let (line, copying, over) = match now {
            Some(Transfer { direction, state }) => match state {
                TransferState::Choosing => (None, false, Over::News),
                TransferState::Running(files) => {
                    (Some(words::copying(direction, files)), true, Over::News)
                }
                TransferState::Over(_) if self.over != Over::News => return Heard::Nothing,
                TransferState::Over(end) => (words::copied(direction, &end), false, Over::Said),
            },
            // What was said of one that is over stays, and one that ran is not said to still.
            None if self.copying => (None, false, Over::News),
            None => return Heard::Nothing,
        };
        let is_news = (&line, copying, over) != (&self.line, self.copying, self.over);
        (self.line, self.copying, self.over) = (line, copying, over);
        match (is_news, brings) {
            (false, _) => Heard::Nothing,
            (true, false) => Heard::News,
            (true, true) => Heard::Files,
        }
    }

    /// Kotton said that the transfer changed. Read how it stands, and what the window shows where
    /// files came in. Says whether any of it changed.
    pub fn told(&mut self, store: &impl Store) -> bool {
        if self.over == Over::Before {
            self.over = Over::News;
        }
        let heard = self.hear(store.transfer());
        if heard == Heard::Files {
            self.read_again(store);
        }
        heard > Heard::Nothing
    }

    /// Kotton said that a file open in another program changed. Read how each stands, delete what
    /// waited for one to end, and read what the window shows where a save came back or a file is
    /// closed. Says whether any of it changed.
    pub fn told_outside(&mut self, store: &impl Store) -> bool {
        self.outside.changed();
        self.hear_outside(store)
    }

    /// After a click, ask how the files open in another program stand where Kotton may never say
    /// it. Says whether any of it changed.
    pub fn after_click(&mut self, store: &impl Store) -> bool {
        self.outside.is_untold() && self.hear_outside(store)
    }

    fn hear_outside(&mut self, store: &impl Store) -> bool {
        let heard = self.outside.hear(store);
        let listed = self.listings();
        let is_over = self.delete_ended(store);
        let is_listed = self.deleted.is_none() && self.listings() != listed;
        if heard == Heard::Files && !is_listed {
            self.read_again(store);
        }
        self.settle(store);
        self.take_down();
        is_over || heard > Heard::Nothing
    }

    /// Read again what the window shows, and say whether any of it changed.
    fn read_again(&mut self, store: &impl Store) -> bool {
        let changed = match &mut self.deleted {
            Some(deleted) => deleted.refresh(store),
            None => self.window.refresh(store),
        };
        let settled = self.settle(store);
        self.take_down();
        changed | settled
    }

    /// Take away a menu, how the last transfer ended and what was told of files, which a click on
    /// anything else does. That files are being copied stays said.
    fn put_away(&mut self) {
        self.up = None;
        self.clicked = None;
        if !self.copying {
            self.line = None;
        }
        self.outside.put_away();
    }

    /// What is said of a transfer.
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
        let file = self.window.chosen().is_some_and(|(entry, _)| !entry.is_dir);
        self.imports() && file
    }

    /// What is told of files opened in another program: one that did not open, whose save came
    /// back or did not, that is done with, or that is not deleted yet.
    pub fn told_of_outside(&self) -> &[Line] {
        self.outside.told()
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

    /// Read how the transfer and the files open in another program stand, delete what waited for
    /// one to end, and read what the window shows, unless it was `just_read` and none of those
    /// changed, and what the sidebar does. Says whether any of it changed.
    pub fn look(&mut self, store: &impl Store, just_read: bool) -> bool {
        let transfer = self.hear(store.transfer()) > Heard::Nothing;
        let outside = self.outside.hear(store) > Heard::Nothing;
        let news = transfer | outside | self.delete_ended(store);
        let was = (self.places, self.sees_deleted);
        self.places = PLACES.map(|place| store.is_folder(place));
        self.ask_deleted(store);
        let mut changed = news || (self.places, self.sees_deleted) != was;
        if self.deleted.is_some() && !self.sees_deleted {
            self.show(store, &Go::Folder(String::new()));
            return true;
        }
        if news || !just_read {
            changed |= self.read_again(store);
        }
        self.take_down();
        changed
    }

    /// Take away a menu whose row is gone, and a list of files of which one at most is open.
    fn take_down(&mut self) {
        let is_there = match (&self.up, &self.deleted) {
            (None, _) => return,
            (Some(Up::Open), _) => self.outside.open_now().len() > 1,
            (Some(Up::Menu(id, _)), Some(deleted)) => deleted.rows().iter().any(|f| f.id == *id),
            (Some(Up::Menu(row, _)), None) => self.window.rows().iter().any(|e| e.path == *row),
        };
        if !is_there {
            self.close();
        }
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
