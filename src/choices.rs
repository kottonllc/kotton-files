// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a row's menu offers, from the top, and the answers to a question, from left to right:
//! `Cancel` is the first of each, and what says yes is at the right edge.

use std::time::Duration;

use kotton_sdk::fs::OutsideState;

use crate::outside::is_open;

/// How long a question has been asked before it takes a yes, so that the second click of a double
/// click never says it, wherever the buttons are.
pub const WAIT: Duration = Duration::from_millis(500);

/// What a press does to what is selected, to the folder whose menu is up, or to the open one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Ask,
    AskFolder,
    /// Make the name of the row a field.
    Rename,
    /// Make a folder in the open one.
    NewFolder,
    Import,
    Export,
    OpenOutside,
    CloseOutside,
    Delete,
    PutBack,
    KeepBoth,
    Cancel,
    /// Ask Kotton for its own card to make a drive on.
    NewDrive,
    /// Ask Kotton for its own card to add this drive, which waits.
    AddDrive(u32),
    /// Ask Kotton for its own card of the open drive.
    DriveSettings,
    /// Open the picker of another drive for it to be moved to, or for a copy.
    MoveTo,
    CopyTo,
    /// Open the drive or the folder in this row of the picker.
    Into(usize),
    /// Go back from what is open in the picker to what it is in.
    Back,
    /// Draw more of the places in the picker, or try again to read them.
    More,
    /// Move or copy it into what is open in the picker.
    Place,
    /// Stop a move or a copy to another drive.
    StopTransfer,
}

impl Does {
    /// Whether it can open a question, or change what a yes to it would do.
    pub fn asks(self) -> bool {
        self.browses()
            || matches!(
                self,
                Does::Ask | Does::AskFolder | Does::PutBack | Does::MoveTo | Does::CopyTo
            )
    }

    /// Whether it goes from place to place in the picker.
    pub fn browses(self) -> bool {
        matches!(self, Does::Into(_) | Does::Back)
    }

    /// Whether it says yes to one.
    pub fn confirms(self) -> bool {
        matches!(self, Does::Delete | Does::KeepBoth | Does::Place)
    }
}

/// One item of a menu, or one button of a question.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub says: &'static str,
    /// The class that dresses it, beside `item` or `button`.
    pub class: &'static str,
    pub does: Does,
    /// Whether a line sets it apart from the item above it.
    pub apart: bool,
}

const fn choice(says: &'static str, class: &'static str, does: Does) -> Choice {
    Choice {
        says,
        class,
        does,
        apart: false,
    }
}

const CANCEL: Choice = choice("Cancel", "", Does::Cancel);
const DELETE: Choice = choice("Delete", "risk", Does::Ask);
const DELETE_APART: Choice = Choice {
    apart: true,
    ..DELETE
};

/// What makes a row's name a field, which is first in its menu.
fn rename(renames: bool) -> Option<Choice> {
    renames.then_some(choice("Rename…", "", Does::Rename))
}

/// The menu of a file. Whether it `renames` is
/// [`Screen::renames`](crate::screen::Screen::renames), whether it `exports` is
/// [`Screen::exports`](crate::screen::Screen::exports),
/// `outside` is how the file stands in another program, and `opens` whether it is of a kind that
/// is opened there. While the person is being asked about that there is nothing to open and nothing
/// to be done with. `crosses` is whether there is another drive for it to go to now, and `leaves`
/// whether it may be taken from its own. One that is open in another program is not moved.
pub fn file(
    renames: bool,
    exports: bool,
    outside: Option<OutsideState>,
    opens: bool,
    crosses: bool,
    leaves: bool,
) -> Vec<Choice> {
    let moves = leaves && !outside.is_some_and(is_open);
    let outside = match outside {
        Some(OutsideState::Asking) => None,
        Some(state) if is_open(state) => Some(choice("Done editing", "", Does::CloseOutside)),
        _ => opens.then_some(choice("Open externally…", "", Does::OpenOutside)),
    };
    let export = exports.then_some(choice("Export…", "", Does::Export));
    let menu = rename(renames).into_iter().chain(outside).chain(export);
    delete_last(menu.chain(across(crosses, moves)).collect())
}

/// What takes a thing to another drive.
fn across(crosses: bool, moves: bool) -> impl Iterator<Item = Choice> {
    let moves = (crosses && moves).then_some(choice("Move to…", "", Does::MoveTo));
    let copies = crosses.then_some(choice("Copy to…", "", Does::CopyTo));
    moves.into_iter().chain(copies)
}

fn delete_last(mut menu: Vec<Choice>) -> Vec<Choice> {
    menu.push(if menu.is_empty() {
        DELETE
    } else {
        DELETE_APART
    });
    menu
}

/// The menu of a folder. The three are as for a file.
pub fn folder(renames: bool, crosses: bool, leaves: bool) -> Vec<Choice> {
    let menu = rename(renames).into_iter();
    delete_last(menu.chain(across(crosses, leaves)).collect())
}

/// The menu of a file in Trash.
pub fn deleted() -> Vec<Choice> {
    vec![choice("Put back", "", Does::PutBack), DELETE_APART]
}

/// The answers to whether to delete something.
pub fn delete() -> Vec<Choice> {
    vec![CANCEL, choice("Delete", "destructive", Does::Delete)]
}

/// The answers to whether to put a file back beside the one that is in its place.
pub fn keep_both() -> Vec<Choice> {
    vec![CANCEL, choice("Keep both", "primary", Does::KeepBoth)]
}

/// The answers to where a thing goes: whether it `moves` there, and whether a place `is_open`.
pub fn place(moves: bool, is_open: bool) -> Vec<Choice> {
    let says = if moves { "Move here" } else { "Copy here" };
    let place = is_open.then_some(choice(says, "primary", Does::Place));
    std::iter::once(CANCEL).chain(place).collect()
}
