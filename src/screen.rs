// SPDX-License-Identifier: AGPL-3.0-or-later
//! The whole window: the sidebar, and beside it a folder of a drive or Trash.

use std::time::{Duration, Instant};

use kotton_sdk::fs::{OutsideState, Transfer, TransferDirection, TransferState};

use crate::choices::{self, Choice, Does, WAIT};
use crate::deleted::{Deleted, Picked};
use crate::drives::{self, Dir, Drive, Facts};
use crate::outside::{is_open, is_opened_outside, At, Ended, Heard, Outside};
use crate::window::{Chosen, Store, Window};
use crate::words::{self, Line};

/// Somewhere a click can lead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Go {
    /// The top of a drive.
    Drive(Dir),
    /// A folder of the open drive, by its path. The top is the empty path.
    Folder(String),
    Deleted,
}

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
    /// The menu of a row, by its path or its deleted file's [`row`](crate::deleted::Kept::row),
    /// and how far down the window the pointer was, in logical pixels.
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
    pub open: Vec<At>,
}

/// A row of the sidebar.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    pub name: String,
    /// Where the drive is, where that is told.
    pub says: Option<String>,
    /// Whether that is another than this device.
    pub away: bool,
    pub to: Go,
    /// Whether the window is there.
    pub here: bool,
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
    /// The person's drives, in the order Kotton gives them.
    drives: Vec<Drive>,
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
    /// Why Kotton was asked for no card of a drive's.
    unasked: Option<Line>,
    /// Whether files are being copied.
    copying: bool,
    over: Over,
    /// The drive that the last transfer was asked for in, by this start.
    asked_in: Option<Dir>,
    /// The files open in another program.
    outside: Outside,
    up: Option<Up>,
    /// The row that the last click was on, by its path, and when that was.
    clicked: Option<(String, Instant)>,
    /// Which of the [`stops`](Self::stops) the Tab key is on.
    stop: Option<Does>,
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
            Go::Drive(dir) => self.window.open_drive(store, *dir),
            Go::Folder(folder) => self.window.open(store, folder),
            Go::Deleted => self.deleted = Some(Deleted::open(store, self.dirs())),
        }
        self.settle(store);
    }

    fn dirs(&self) -> Vec<Dir> {
        self.drives.iter().map(|drive| drive.dir).collect()
    }

    /// Read which drives there are and what each is, and say whether that changed. The open drive
    /// stays open while it is there, and where it is not the first is shown.
    fn read_drives(&mut self, store: &impl Store) -> bool {
        let drives = store.drives();
        if drives == self.drives {
            return false;
        }
        self.drives = drives;
        let dirs = self.dirs();
        if !dirs.contains(&self.window.dir()) {
            self.left += self.window.listings();
            self.window = Window::of(dirs.first().copied().unwrap_or_default());
            if self.deleted.is_none() {
                (self.up, self.clicked) = (None, None);
                if !dirs.is_empty() {
                    self.window.open(store, "");
                }
            }
        }
        if let Some(deleted) = &mut self.deleted {
            deleted.set_drives(dirs);
        }
        true
    }

    /// Kotton said that the drives changed. Read them, and Trash where that is what the window
    /// shows. Says whether any of it changed.
    pub fn told_drives(&mut self, store: &impl Store) -> bool {
        if !self.read_drives(store) {
            return false;
        }
        // A file of a drive that is gone is no longer told of.
        self.hear_outside(store, &[]);
        self.ask_deleted(store);
        if self.deleted.is_some() {
            self.read_again(store);
        }
        true
    }

    /// Leave Trash where this app may no longer see it, and say whether it was left.
    fn settle(&mut self, store: &impl Store) -> bool {
        let is_refused = self.deleted.as_ref().is_some_and(Deleted::is_refused);
        if is_refused {
            self.sees_deleted = false;
            self.show(store, &Go::Folder(String::new()));
        }
        is_refused
    }

    /// Ask whether this app may see what was deleted, of the drives in turn until one says so.
    fn ask_deleted(&mut self, store: &impl Store) {
        let mut sees = self.drives.is_empty();
        self.unsure = false;
        for drive in &self.drives {
            match store.deleted(drive.dir, None, 1) {
                Ok(_) => {
                    sees = true;
                    break;
                }
                // That it could not be asked now says nothing of whether it may be.
                Err(why) => self.unsure |= !words::refused(&why),
            }
        }
        self.unsure &= !sees;
        if !self.unsure {
            self.sees_deleted = sees;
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
        } else if !self.outside.is_asked(&self.at(row)) {
            self.act_outside(store, Does::OpenOutside);
        }
    }

    /// Select a row by its path, or a deleted file by its row, or open a folder.
    pub fn press(&mut self, store: &impl Store, row: &str) {
        self.put_away();
        match &mut self.deleted {
            Some(deleted) => deleted.press(row),
            None => self.window.press(store, row),
        }
        self.settle(store);
    }

    /// Open the menu of a row, as [`press`](Self::press) knows it, and select the file it is of.
    /// `y` is how far down the window the pointer was.
    pub fn menu(&mut self, row: &str, y: f64) {
        self.put_away();
        match &mut self.deleted {
            Some(deleted) => deleted.press(row),
            None => self.window.pick(row),
        }
        self.up = Some(Up::Menu(row.to_owned(), y));
        // A right click comes with no press of the pointer.
        self.leave_stop();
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
                (file, Picked::Taken) => (
                    words::taken(file, &self.name(file.dir)),
                    choices::keep_both(),
                ),
                _ => return None,
            },
            None => match self.window.chosen()? {
                (entry, Chosen::Asking) => {
                    let open = self.outside.is_open(self.window.dir(), entry);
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
    pub fn done(&mut self, store: &impl Store, at: &At) {
        self.put_away();
        self.outside.close(store, at);
    }

    /// What is said at the bottom of the window: how a transfer stands, what is told of files, and
    /// which are open in another program. Where one is, the last line about it stands in place of
    /// saying so.
    pub fn foot(&self) -> Foot {
        let own = self.line.iter().chain(&self.unasked);
        let told = own.chain(self.outside.told()).cloned();
        let mut lines: Vec<(Line, bool)> = told.map(|line| (line, false)).collect();
        if let Some(line) = self.of_chosen() {
            // That its copy is held is told once in Kotton's words too.
            let is_told = |(told, _): &(Line, bool)| told.of == line.of;
            if line.problem || !lines.iter().any(is_told) {
                lines.push((line, false));
            }
        }
        let open = self.outside.open_now();
        let mut open: Vec<At> = open.into_iter().cloned().collect();
        if let [at] = open.as_slice() {
            let about = |(line, _): &&mut (Line, bool)| line.of.as_ref() == Some(at);
            match lines.iter_mut().rev().find(about) {
                Some((_, done)) => *done = true,
                None => {
                    let line = words::news(words::last(&at.path), words::IS_OPEN.to_owned());
                    lines.push((line.of(at), true));
                }
            }
            open.clear();
        }
        Foot { lines, open }
    }

    /// What is said of the selected file for as long as it is selected: why it was not deleted or
    /// put back, that it is gone, or that a program held its copy.
    fn of_chosen(&self) -> Option<Line> {
        let (at, why) = match &self.deleted {
            Some(deleted) => {
                let (file, stands) = deleted.picked()?;
                let why = match stands {
                    Picked::Failed(why) => why,
                    Picked::Gone => words::GONE,
                    _ => return None,
                };
                let (dir, path) = (file.dir, file.path.clone());
                (At { dir, path }, why)
            }
            None => match self.window.chosen()? {
                (entry, Chosen::Kept(why)) => (self.at(&entry.path), why),
                (entry, Chosen::Gone) => (self.at(&entry.path), words::GONE),
                (entry, _) => {
                    let state = self.stands_outside(&entry.path)?;
                    let name = entry.name();
                    let held =
                        || words::news(name, words::HELD.to_owned()).of(&self.at(&entry.path));
                    return (state == OutsideState::NotRemoved).then(held);
                }
            },
        };
        Some(words::trouble(words::last(&at.path), why.to_owned()).of(&at))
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
            (_, Does::NewDrive) => {
                let asked = store.ask_new_drive();
                self.unasked = asked.err().map(|_| words::no_new_drive());
            }
            (_, Does::DriveSettings) => self.ask_settings(store),
            (Some(deleted), Does::Ask) => deleted.ask(),
            (Some(deleted), Does::Delete) => deleted.delete_now(store),
            (Some(deleted), Does::PutBack) => deleted.put_back(store),
            (Some(deleted), Does::KeepBoth) => deleted.keep_both(store),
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

    /// Ask for files to be brought into the open folder, or for a copy of the selected file. One
    /// transfer is at a time, whichever drive it is of, and beside one that is not over nothing is
    /// asked.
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
        let dir = self.window.dir();
        let asked = match way {
            _ if !self.dirs().contains(&dir) => return,
            TransferDirection::BringingIn => store.import_into(dir, self.window.folder()),
            TransferDirection::SavingOut => match self.window.chosen() {
                Some((file, Chosen::Quiet | Chosen::Kept(_))) if !file.is_dir => {
                    store.export_copy(dir, std::slice::from_ref(&file.path))
                }
                _ => return,
            },
        };
        match asked {
            Ok(()) => {
                self.line = None;
                self.over = Over::Before;
                self.asked_in = Some(dir);
            }
            Err(answer) => self.line = Some(words::unasked(&answer, way)),
        }
    }

    /// Take the question away again where it cannot be deleted now.
    fn keep_if_held(&mut self) {
        let held = match self.window.chosen() {
            Some((what, Chosen::Asking)) => self.outside.is_held(self.window.dir(), what),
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
        match self.outside.end(store, self.window.dir(), &what) {
            Ended::All => self.window.delete(store),
            Ended::NotYet | Ended::No => self.window.keep(),
        }
    }

    /// Make the delete that waited for files to end, if they did as they should. Says whether it
    /// waits no more.
    fn delete_ended(&mut self, store: &impl Store) -> bool {
        let Some((dir, what, is_deleted)) = self.outside.ended() else {
            return false;
        };
        if is_deleted {
            if let Err(why) = self.window.remove(store, dir, &what) {
                self.outside.tell(dir, &what.path, why);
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
        let at = self.at(&file.path);
        if !self.offers().iter().any(|item| item.does == does) {
            let stands = self.stands_outside(&at.path);
            let is_out = stands.is_some_and(|s| is_open(s) || s == OutsideState::Asking);
            if does == Does::OpenOutside && !is_out && !is_opened_outside(&at.path) {
                self.outside.tell(at.dir, &at.path, words::KIND_REFUSED);
            }
            return;
        }
        match does {
            Does::CloseOutside => self.outside.close(store, &at),
            _ => self.outside.open(store, at),
        }
    }

    /// Take in how the transfer stands, and say what that changed. One that brings files in
    /// changes the person's, and is listed once, when it is over, unless the window shows a folder
    /// of another drive.
    fn hear(&mut self, now: Option<Transfer>) -> Heard {
        let brings = now.as_ref().is_some_and(|transfer| {
            let some = match &transfer.state {
                TransferState::Choosing | TransferState::Running(_) => false,
                TransferState::Over(end) => end.copied > 0 || end.cut_short,
            };
            let shown = self.window.dir();
            let is_shown = self.deleted.is_some() || self.asked_in.is_none_or(|dir| dir == shown);
            some && is_shown && transfer.direction == TransferDirection::BringingIn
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
        self.hear_outside(store, &self.dirs())
    }

    /// After a click, ask how the files open in another program stand where Kotton may never say
    /// it. Says whether any of it changed.
    pub fn after_click(&mut self, store: &impl Store) -> bool {
        let untold = self.outside.untold();
        !untold.is_empty() && self.hear_outside(store, &untold)
    }

    fn hear_outside(&mut self, store: &impl Store, ask: &[Dir]) -> bool {
        let (dirs, shown) = (self.dirs(), self.shown());
        let heard = self.outside.hear(store, &dirs, ask, shown);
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

    /// The one drive whose files the window shows. Trash is of all.
    fn shown(&self) -> Option<Dir> {
        self.deleted.is_none().then(|| self.window.dir())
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
        self.unasked = None;
        self.outside.put_away();
    }

    /// What is said of a transfer.
    pub fn line(&self) -> Option<&Line> {
        self.line.as_ref()
    }

    /// Whether files can be brought in: beside the path of a folder, while none are being copied.
    pub fn imports(&self) -> bool {
        self.deleted.is_none() && !self.drives.is_empty() && !self.copying
    }

    /// Whether the open drive has settings: while its files are on show, where Kotton says that
    /// this device keeps it.
    pub fn has_settings(&self) -> bool {
        let open = self.drives.iter().find(|d| Some(d.dir) == self.shown());
        let facts = open.and_then(|drive| drive.facts.as_ref());
        facts.is_some_and(Facts::is_here)
    }

    fn ask_settings(&mut self, store: &impl Store) {
        if self.has_settings() {
            let asked = store.ask_drive_settings(self.window.dir());
            self.unasked = asked.err().map(|why| words::no_settings(&why));
        }
    }

    /// What the Tab key goes through, in order. The compositor gives an app's window the keys and
    /// no element the focus, so Files keeps where Tab is, and only for what asks for a card.
    fn stops(&self) -> Vec<Does> {
        let settings = self.has_settings().then_some(Does::DriveSettings);
        std::iter::once(Does::NewDrive).chain(settings).collect()
    }

    /// Whether a question, a menu or the list of open files is over the stops.
    fn is_covered(&self) -> bool {
        self.up.is_some() || self.question().is_some()
    }

    /// Go to the next stop or `back` to the one before, unless something is over them. Says
    /// whether it did.
    pub fn tab(&mut self, back: bool) -> bool {
        if self.is_covered() {
            return false;
        }
        let stops = self.stops();
        let at = stops.iter().position(|stop| Some(*stop) == self.stop);
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => stops.len() - 1,
            (Some(at), false) => (at + 1) % stops.len(),
            (Some(at), true) => (at + stops.len() - 1) % stops.len(),
        };
        self.stop = Some(stops[next]);
        true
    }

    /// The stop that Tab is on, which Enter and Space press.
    pub fn stop(&self) -> Option<Does> {
        let is_there = |stop: &Does| !self.is_covered() && self.stops().contains(stop);
        self.stop.filter(is_there)
    }

    /// Take Tab off its stop, which the pointer does. Says whether it was on one.
    pub fn leave_stop(&mut self) -> bool {
        self.stop.take().is_some()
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

    /// How a file of the open drive stands in another program, or `None` where it was not asked for.
    pub fn stands_outside(&self, path: &str) -> Option<OutsideState> {
        self.outside.state(&self.at(path))
    }

    /// How many times the store was asked to list what the window shows.
    pub fn listings(&self) -> u64 {
        let shown = self.deleted.as_ref().map_or(0, Deleted::listings);
        self.window.listings() + self.left + shown
    }

    /// Read which drives there are and what each is, how the transfer and the files open in another
    /// program stand, and whether Trash may be seen. Delete what waited for a file to end, and read
    /// what the window shows, unless it was `just_read` and nothing of those files changed. Says
    /// whether any of it changed. The first of these opens the first drive.
    pub fn look(&mut self, store: &impl Store, just_read: bool) -> bool {
        let listed = self.listings();
        let drives = self.read_drives(store);
        let just_read = just_read || self.listings() != listed;
        let transfer = self.hear(store.transfer()) > Heard::Nothing;
        let (dirs, shown) = (self.dirs(), self.shown());
        let outside = self.outside.hear(store, &dirs, &dirs, shown) > Heard::Nothing;
        let news = transfer | outside | self.delete_ended(store);
        let saw = self.sees_deleted;
        self.ask_deleted(store);
        let mut changed = drives || news || self.sees_deleted != saw;
        if self.deleted.is_some() && !self.sees_deleted {
            self.show(store, &Go::Folder(String::new()));
            return true;
        }
        let has_list = self.deleted.is_some() || !self.drives.is_empty();
        if (news || !just_read) && has_list {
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
            (Some(Up::Menu(id, _)), Some(deleted)) => deleted.rows().iter().any(|f| f.row() == *id),
            (Some(Up::Menu(row, _)), None) => self.window.rows().iter().any(|e| e.path == *row),
        };
        if !is_there {
            self.close();
        }
    }

    /// The rows of the sidebar: each drive, and Trash.
    pub fn sidebar(&self) -> Vec<Side> {
        let drives = self.drives.iter().map(|drive| Side {
            name: self.name(drive.dir),
            says: drive.facts.as_ref().map(words::hosted_by),
            away: drive.facts.as_ref().is_some_and(|facts| !facts.is_here()),
            to: Go::Drive(drive.dir),
            here: self.shown() == Some(drive.dir),
        });
        let trash = self.sees_deleted.then(|| Side {
            name: words::DELETED.to_owned(),
            says: None,
            away: false,
            to: Go::Deleted,
            here: self.deleted.is_some(),
        });
        drives.chain(trash).collect()
    }

    /// Whether there is no drive to show, and Trash is not what the window shows.
    pub fn has_nothing(&self) -> bool {
        self.drives.is_empty() && self.deleted.is_none()
    }

    /// What a drive is called.
    pub fn name(&self, dir: Dir) -> String {
        drives::name(&self.drives, dir)
    }

    /// What the drive of a file is called, where there is more than one drive.
    pub fn name_among(&self, dir: Dir) -> Option<String> {
        (self.drives.len() > 1).then(|| self.name(dir))
    }

    /// Trash, or each step on the way to the open folder, its drive first.
    pub fn path(&self) -> Vec<(String, Go)> {
        let Some(open) = self.shown() else {
            return vec![(words::DELETED.to_owned(), Go::Deleted)];
        };
        let drive = (self.name(open), Go::Drive(open));
        let steps = self.window.path().into_iter();
        let folders = steps.map(|(name, to)| (name, Go::Folder(to)));
        std::iter::once(drive).chain(folders).collect()
    }

    /// Where a file of the open drive is.
    fn at(&self, path: &str) -> At {
        At {
            dir: self.window.dir(),
            path: path.to_owned(),
        }
    }
}
