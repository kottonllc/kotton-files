// SPDX-License-Identifier: AGPL-3.0-or-later
//! The whole window: the sidebar, and beside it a folder of a drive or Trash.

use std::rc::Rc;
use std::time::{Duration, Instant};

use kotton_sdk::fs::{OutsideState, Transfer, TransferDirection, TransferState};

use crate::across::{Picker, Places, Sent};
use crate::choices::{self, Choice, Does, WAIT};
use crate::deleted::{Deleted, Picked};
use crate::drives::{self, Dir, Drive, Facts, Waiting};
use crate::outside::{is_open, is_opened_outside, At, Ended, Heard, Outside};
use crate::rename::Renaming;
use crate::window::{above, Chosen, End, Entry, Store, Window};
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
    /// Whether the first line is of what can be stopped.
    pub stops: bool,
}

/// A row of the sidebar, or of the picker.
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
    /// Those that are not added on this computer.
    waiting: Vec<Waiting>,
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
    /// Why Kotton was asked for no card of a drive's, or why no folder was made.
    unasked: Option<Line>,
    /// Whether Kotton was asked for the card that makes a drive, and nothing was pressed since.
    awaits_drive: bool,
    /// When a folder was last asked for.
    made: Option<Instant>,
    /// Whether files are being copied.
    copying: bool,
    over: Over,
    /// The drives that the last transfer asked for by this start changes, or none.
    changes: Vec<Dir>,
    /// What that takes to another drive, if it does.
    sent: Option<Sent>,
    /// The picker of another drive.
    picker: Option<Picker>,
    /// The row whose name is a field.
    renaming: Option<Renaming>,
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
    /// stays open while it is there, and where it is not the first is shown. The one drive that is
    /// new after an ask for the card that makes one is opened.
    fn read_drives(&mut self, store: &impl Store) -> bool {
        let drives = store.drives();
        if drives == self.drives {
            return false;
        }
        let was = self.dirs();
        self.drives = drives;
        let dirs = self.dirs();
        let mut new = dirs.iter().copied().filter(|dir| !was.contains(dir));
        let made = match (
            std::mem::take(&mut self.awaits_drive),
            new.next(),
            new.next(),
        ) {
            (true, Some(dir), None) => Some(dir),
            _ => None,
        };
        let is_there = |picker: &Picker| dirs.contains(&picker.from);
        self.picker = self.picker.take().filter(is_there);
        if let Some(picker) = &mut self.picker {
            let is_there = |open: &Window| dirs.contains(&open.dir());
            picker.open = picker.open.take().filter(is_there);
        }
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
        if let Some(dir) = made.filter(|dir| self.shown() != Some(*dir)) {
            self.show(store, &Go::Drive(dir));
        }
        true
    }

    /// Read which drives wait to be added, and say whether that changed.
    pub fn read_waiting(&mut self, store: &impl Store) -> bool {
        let waiting = store.available_drives();
        let changed = waiting != self.waiting;
        self.waiting = waiting;
        changed
    }

    /// The drives that wait to be added, in the order Kotton gives them.
    pub fn waiting(&self) -> &[Waiting] {
        &self.waiting
    }

    /// Kotton said that the drives changed. Read them, and Trash where that is what the window
    /// shows. Says whether any of it changed.
    pub fn told_drives(&mut self, store: &impl Store) -> bool {
        let waiting = self.read_waiting(store);
        if !self.read_drives(store) {
            return waiting;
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
            Some((entry, _)) if entry.is_dir => {
                choices::folder(self.renames(), self.crosses(), self.writes())
            }
            Some((entry, _)) => choices::file(
                self.renames(),
                self.exports(),
                self.stands_outside(&entry.path),
                is_opened_outside(&entry.path),
                self.crosses(),
                self.writes(),
            ),
            None => Vec::new(),
        }
    }

    /// Take away the menu or the list that is up, which a click elsewhere does.
    pub fn close(&mut self) {
        // A folder is taken up for its menu alone.
        let was_menu = matches!(self.up.take(), Some(Up::Menu(..)));
        if was_menu && self.window.chosen().is_some_and(|(e, _)| e.is_dir) {
            self.window.keep();
        }
    }

    /// Escape puts back a row that is being renamed, answers a question with no, or takes away what
    /// is up. Says whether there was any of them.
    pub fn escape(&mut self) -> bool {
        if self.leave_name() {
            return true;
        }
        if self.picker.take().is_some() {
            return true;
        }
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
        let stops = self.can_stop();
        Foot { lines, open, stops }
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
        match (&mut self.picker, &mut self.deleted) {
            (Some(picker), _) => {
                if let Some(open) = &mut picker.open {
                    open.more(store);
                }
            }
            (None, Some(deleted)) => deleted.more(store),
            (None, None) => self.window.more(store),
        }
        self.settle(store);
    }

    /// Do what a button says, to what is selected in what the window shows or to the open folder.
    ///
    /// Every question is asked and answered here, and a yes before it has been asked for [`WAIT`]
    /// does nothing. The `clock` is read after the question is there, so that a slow store takes
    /// none of that time. Nor does it take any of the [`TWICE`] in which another press of what makes
    /// a folder makes none.
    pub fn act(&mut self, store: &impl Store, does: Does, clock: impl Fn() -> Instant) {
        if does == Does::NewFolder {
            let is_soon = |at| clock().duration_since(at) < TWICE;
            if self.made.is_some_and(is_soon) {
                self.made = Some(clock());
                return;
            }
        }
        self.put_away();
        let waited = |asked| clock().duration_since(asked) >= WAIT;
        let has_waited = self.asked.is_some_and(waited);
        // Nor does the second click of the one that opened a place go on from there.
        let is_open = self.picker.as_ref().is_some_and(|p| p.open.is_some());
        if (does.confirms() || does.browses() && is_open) && !has_waited {
            return;
        }
        match (&mut self.deleted, does) {
            (_, Does::NewDrive) => {
                let asked = store.ask_new_drive();
                self.awaits_drive = asked.is_ok();
                self.unasked = asked.err().map(|_| words::no_new_drive());
            }
            // Why no card came is not said: the row is there to press again.
            (_, Does::AddDrive(drive)) => _ = store.ask_add_drive(drive),
            (_, Does::DriveSettings) => self.ask_settings(store),
            (_, Does::MoveTo | Does::CopyTo) => self.pick_place(does),
            (_, Does::Rename) => self.begin_rename(),
            (_, Does::Into(row)) => self.go_into(store, row),
            (_, Does::Back) => self.go_back(store),
            (_, Does::More) => self.more(store),
            (_, Does::Place) => self.send(store),
            (_, Does::StopTransfer) => self.stop_transfer(store),
            (_, Does::Cancel) if self.picker.is_some() => self.picker = None,
            (Some(deleted), Does::Ask) => deleted.ask(),
            (Some(deleted), Does::Delete) => deleted.delete_now(store),
            (Some(deleted), Does::PutBack) => deleted.put_back(store),
            (Some(deleted), Does::KeepBoth) => deleted.keep_both(store),
            (Some(deleted), Does::Cancel) => deleted.cancel(),
            (None, Does::NewFolder) => {
                if self.makes_folders() {
                    let is_made = self.window.make_folder(store);
                    self.unasked = (!is_made).then(words::no_new_folder);
                    self.made = Some(clock());
                }
            }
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
                | Does::NewFolder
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

    /// Whether what is selected can be renamed: Files may write in the drive, and neither it nor a
    /// file in it is open in another program or being asked about.
    pub fn renames(&self) -> bool {
        let dir = self.window.dir();
        let is_free = |(what, _): (&Entry, _)| !self.outside.is_open_or_asked(dir, what);
        self.writes() && self.window.chosen().is_some_and(is_free)
    }

    /// Make the name of the row whose menu it was a field.
    fn begin_rename(&mut self) {
        if !self.offers().iter().any(|item| item.does == Does::Rename) {
            return;
        }
        let what = self.window.chosen().map(|(what, _)| self.at(&what.path));
        self.renaming = what.map(Renaming::of);
        self.window.keep();
        self.leave_stop();
    }

    /// The row that is being renamed, while it is there.
    pub fn renaming(&self) -> Option<&Renaming> {
        self.renaming.as_ref().filter(|renaming| {
            let is_it = |e: &Rc<Entry>| e.path == renaming.at.path;
            self.shown() == Some(renaming.at.dir) && self.window.rows().iter().any(is_it)
        })
    }

    /// The field of that row holds this now. Says whether what is drawn changed.
    pub fn typed(&mut self, name: String) -> bool {
        let renaming = self.renaming.as_mut();
        renaming.is_some_and(|renaming| renaming.typed(name))
    }

    /// Put that row back with the name it has. Says whether there was one.
    pub fn leave_name(&mut self) -> bool {
        self.renaming.take().is_some()
    }

    /// Enter in the field: ask for the name that was typed, and select the row under it. A name left
    /// empty or as it was asks for nothing. Of one that is refused, the row says why, and Enter
    /// again within [`TWICE`] of that asks nothing, so that a key pressed twice asks once.
    pub fn rename(&mut self, store: &impl Store, clock: impl Fn() -> Instant) {
        let Some(renaming) = self.renaming().cloned() else {
            return;
        };
        let Some(name) = renaming.new_name() else {
            self.leave_name();
            return;
        };
        if renaming.is_just_refused(clock(), TWICE) {
            return;
        }
        let Err(answer) = self.window.rename(store, &renaming.at.path, name) else {
            self.leave_name();
            return;
        };
        let why = words::not_renamed(&answer, name);
        if why == words::NOT_RENAMED {
            self.read_again(store);
        }
        if let Some(renaming) = &mut self.renaming {
            renaming.refuse(why, clock());
        }
    }

    /// The drives but this one that Files may write in.
    fn others(&self, dir: Dir) -> impl Iterator<Item = &Drive> {
        let drives = self.drives.iter();
        drives.filter(move |drive| drive.writes && drive.dir != dir)
    }

    /// Whether a row can go to another drive: one is held to write, and no files are being copied.
    fn crosses(&self) -> bool {
        self.imports() && self.others(self.window.dir()).next().is_some()
    }

    /// Whether Files may write in the open drive.
    fn writes(&self) -> bool {
        let dir = self.window.dir();
        self.drives.iter().any(|d| d.dir == dir && d.writes)
    }

    /// Ask where to move the row whose menu it was, or a copy of it.
    fn pick_place(&mut self, does: Does) {
        let Some((what, _)) = self.window.chosen() else {
            return;
        };
        if !self.offers().iter().any(|item| item.does == does) {
            return;
        }
        let way = match does {
            Does::MoveTo => TransferDirection::MovingAcross,
            _ => TransferDirection::CopyingAcross,
        };
        self.picker = Some(Picker {
            way,
            from: self.window.dir(),
            what: what.clone(),
            open: None,
        });
        self.window.keep();
        self.leave_stop();
    }

    /// What the picker shows, while it is up.
    pub fn places(&self) -> Option<Places> {
        let picker = self.picker.as_ref()?;
        let row = |name: String, away, to| Side {
            name,
            says: None,
            away,
            to,
            here: false,
        };
        let drive = |drive: &Drive| {
            let away = drive.facts.as_ref().is_some_and(|facts| !facts.is_here());
            row(self.name(drive.dir), away, Go::Drive(drive.dir))
        };
        let folder = |e: &Entry| row(e.name().to_owned(), false, Go::Folder(e.path.clone()));
        let (at, open, rows, end) = match &picker.open {
            None => {
                let drives = self.others(picker.from).map(drive).collect();
                (String::new(), None, drives, End::All)
            }
            Some(open) => {
                let name = match open.folder() {
                    "" => self.name(open.dir()),
                    path => words::last(path).to_owned(),
                };
                let (folders, end) = open.folders();
                let at = open.dir().row(open.folder());
                (at, Some(name), folders.map(folder).collect(), end)
            }
        };
        let moves = picker.way == TransferDirection::MovingAcross;
        Some(Places {
            asks: words::where_to(picker.what.name(), moves),
            answers: choices::place(moves, open.is_some()),
            at,
            open,
            rows,
            end,
        })
    }

    fn go_into(&mut self, store: &impl Store, row: usize) {
        let rows = self.places().map(|places| places.rows).unwrap_or_default();
        let to = rows.into_iter().nth(row).map(|side| side.to);
        let Some(picker) = &mut self.picker else {
            return;
        };
        match (to, &mut picker.open) {
            (Some(Go::Drive(dir)), open) => open.insert(Window::of(dir)).open(store, ""),
            (Some(Go::Folder(path)), Some(open)) => open.open(store, &path),
            _ => return,
        }
        self.leave_stop();
    }

    /// Show in the picker the folder that the open one is in, or the drives.
    fn go_back(&mut self, store: &impl Store) {
        if let Some(picker) = &mut self.picker {
            match &mut picker.open {
                Some(open) if !open.folder().is_empty() => {
                    let to = above(open.folder()).to_owned();
                    open.open(store, &to);
                }
                open => *open = None,
            }
            self.leave_stop();
        }
    }

    /// Ask for the move or the copy into what is open in the picker, and take the picker away.
    fn send(&mut self, store: &impl Store) {
        let Some(Picker {
            way,
            from,
            what,
            open: Some(open),
        }) = self.picker.take()
        else {
            return;
        };
        if !self.is_free(store) {
            return;
        }
        let thing = At {
            dir: from,
            path: what.path.clone(),
        };
        let to = At {
            dir: open.dir(),
            path: open.folder().to_owned(),
        };
        let moves = way == TransferDirection::MovingAcross;
        let asked = if moves {
            store.move_to(&thing, &to)
        } else {
            store.copy_to(&thing, &to)
        };
        if let Err(answer) = asked {
            self.line = Some(words::unasked(&answer, way));
            return;
        }
        let sent = Sent {
            way,
            what,
            from,
            from_name: self.name(from),
            to_name: self.name(to.dir),
            is_stopped: false,
        };
        // No dialog comes first, so it is under way from here.
        self.line = Some(words::crossing(&sent, 0));
        self.copying = true;
        self.over = Over::Before;
        self.changes = moves.then_some(from).into_iter().chain([to.dir]).collect();
        self.sent = Some(sent);
    }

    /// Whether a move or a copy to another drive is under way that was not stopped.
    fn can_stop(&self) -> bool {
        self.copying && self.sent.as_ref().is_some_and(|sent| !sent.is_stopped)
    }

    /// Stop it. How it ended is told when Kotton says so, also where it was over already.
    fn stop_transfer(&mut self, store: &impl Store) {
        if self.can_stop() && store.stop_transfer().is_ok() {
            if let Some(sent) = &mut self.sent {
                sent.is_stopped = true;
            }
        }
    }

    /// Whether no transfer stands in the way of another. One is at a time, whichever drive it is
    /// of, and beside one that is not over nothing is asked.
    fn is_free(&mut self, store: &impl Store) -> bool {
        let now = store.transfer();
        let is_over = |now: &Transfer| matches!(now.state, TransferState::Over(_));
        let is_free = now.as_ref().is_none_or(is_over);
        // An import that ended before Kotton's word of it is heard here, and the word is no news.
        if self.hear(now) == Heard::Files {
            self.read_again(store);
        }
        is_free
    }

    /// Ask for files to be brought into the open folder, or for a copy of the selected file.
    fn ask_transfer(&mut self, store: &impl Store, way: TransferDirection) {
        if !self.is_free(store) {
            return;
        }
        let dir = self.window.dir();
        let asked = match way {
            _ if !self.dirs().contains(&dir) => return,
            TransferDirection::BringingIn => store.import_into(dir, self.window.folder()),
            _ => match self.window.chosen() {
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
                self.changes = vec![dir];
                self.sent = None;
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

    /// Take in how the transfer stands, and say what that changed. One that brings files into a
    /// drive changes the person's, and is listed once, when it is over, unless the window shows a
    /// folder of a drive it does not change.
    fn hear(&mut self, now: Option<Transfer>) -> Heard {
        let brings = now.as_ref().is_some_and(|transfer| {
            let some = match &transfer.state {
                TransferState::Choosing | TransferState::Running(_) => false,
                // A folder can come in with no file.
                TransferState::Over(end) => {
                    end.copied > 0 || end.cut_short || end.kept_as.is_some()
                }
            };
            let shown = self.window.dir();
            let is_known = !self.changes.is_empty();
            let is_shown = self.deleted.is_some() || !is_known || self.changes.contains(&shown);
            some && is_shown && transfer.direction != TransferDirection::SavingOut
        });
        let (line, copying, over) = match now {
            Some(Transfer { direction, state }) => match state {
                TransferState::Choosing => (None, false, Over::News),
                TransferState::Running(files) => {
                    let line = match self.sent_by(direction) {
                        Some(sent) => words::crossing(sent, files),
                        None => words::copying(direction, files),
                    };
                    (Some(line), true, Over::News)
                }
                TransferState::Over(_) if self.over != Over::News => return Heard::Nothing,
                TransferState::Over(end) => {
                    let line = match self.sent_by(direction) {
                        Some(sent) => words::crossed(sent, &end),
                        None => words::copied(direction, &end),
                    };
                    let gone = self.sent_by(direction).filter(|_| end.removed);
                    let gone = gone.filter(|sent| sent.from == self.window.dir());
                    if let Some(what) = gone.map(|sent| sent.what.clone()) {
                        self.window.forget(&what);
                    }
                    (line, false, Over::Said)
                }
            },
            // What was said of one that is over stays, and one that ran is not said to still.
            None if self.copying && self.over != Over::Before => (None, false, Over::News),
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

    /// What this start sent to another drive, where a transfer that goes this way is of that.
    fn sent_by(&self, way: TransferDirection) -> Option<&Sent> {
        self.sent.as_ref().filter(|sent| sent.way == way)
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

    /// After a click, ask what Kotton may never say: how the files open in another program stand.
    /// Says whether any of it changed.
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

    /// Take away a menu, the field of a name, how the last transfer ended and what was told of files,
    /// which a click on anything else does. That files are being copied stays said.
    fn put_away(&mut self) {
        self.up = None;
        self.clicked = None;
        self.renaming = None;
        if !self.copying {
            self.line = None;
        }
        self.unasked = None;
        self.awaits_drive = false;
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

    /// Whether a folder can be made: in the open one, where Files may write in its drive.
    pub fn makes_folders(&self) -> bool {
        self.deleted.is_none() && self.writes()
    }

    /// Whether a row that is selected is that for its menu or a question about it.
    pub fn is_held(&self, row: &str) -> bool {
        self.menu_of(row).is_some() || self.question().is_some()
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
    /// no element the focus, so Files keeps where Tab is, and only for what asks for a card, for
    /// what makes a folder, for what stops a transfer, and for the picker while it is up.
    fn stops(&self) -> Vec<Does> {
        if let Some(places) = self.places() {
            let back = places.open.is_some().then_some(Does::Back);
            let rows = (0..places.rows.len()).map(Does::Into);
            let answers = places.answers.iter().map(|answer| answer.does);
            let more = (places.end != End::All).then_some(Does::More);
            let places = back.into_iter().chain(rows).chain(more);
            return places.chain(answers).collect();
        }
        let settings = self.has_settings().then_some(Does::DriveSettings);
        let stops = self.can_stop().then_some(Does::StopTransfer);
        let folder = self.makes_folders().then_some(Does::NewFolder);
        let waiting = self.waiting.iter().map(|w| Does::AddDrive(w.drive));
        let first = waiting.chain(std::iter::once(Does::NewDrive));
        first.chain(settings).chain(folder).chain(stops).collect()
    }

    /// Whether a question, a menu or the list of open files is over the stops, or the keys are a
    /// field's.
    fn is_covered(&self) -> bool {
        self.up.is_some() || self.question().is_some() || self.renaming().is_some()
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

    /// A press of the pointer, wherever it is. The card that makes a drive is gone by then. Says
    /// whether Tab was on a stop, which the pointer takes it off.
    pub fn pointed(&mut self) -> bool {
        self.awaits_drive = false;
        self.leave_stop()
    }

    /// Take Tab off its stop. Says whether it was on one.
    fn leave_stop(&mut self) -> bool {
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

    /// [`look`](Self::look) as the person turns to the window, and at the drives that wait too.
    pub fn look_again(&mut self, store: &impl Store) -> bool {
        self.read_waiting(store) | self.look(store, false)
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

    /// Take away a menu or a field whose row is gone, and a list of files of which one at most is
    /// open.
    fn take_down(&mut self) {
        if self.renaming().is_none() {
            self.renaming = None;
        }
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
