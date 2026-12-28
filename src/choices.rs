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
    /// Ask Kotton for its own card of the open drive.
    DriveSettings,
}

impl Does {
    /// Whether it can open a question.
    pub fn asks(self) -> bool {
        matches!(self, Does::Ask | Does::AskFolder | Does::PutBack)
    }

    /// Whether it says yes to one.
    pub fn confirms(self) -> bool {
        matches!(self, Does::Delete | Does::KeepBoth)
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

/// The menu of a file. Whether it `exports` is [`Screen::exports`](crate::screen::Screen::exports),
/// `outside` is how the file stands in another program, and `opens` whether it is of a kind that
/// is opened there. While the person is being asked about that there is nothing to open and nothing
/// to be done with.
pub fn file(exports: bool, outside: Option<OutsideState>, opens: bool) -> Vec<Choice> {
    let outside = match outside {
        Some(OutsideState::Asking) => None,
        Some(state) if is_open(state) => Some(choice("Done editing", "", Does::CloseOutside)),
        _ => opens.then_some(choice("Open externally…", "", Does::OpenOutside)),
    };
    let export = exports.then_some(choice("Export…", "", Does::Export));
    let mut menu: Vec<_> = outside.into_iter().chain(export).collect();
    menu.push(if menu.is_empty() {
        DELETE
    } else {
        DELETE_APART
    });
    menu
}

/// The menu of a folder.
pub fn folder() -> Vec<Choice> {
    vec![DELETE]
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
