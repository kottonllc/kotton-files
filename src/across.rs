// SPDX-License-Identifier: AGPL-3.0-or-later
//! A file or a folder on its way to another drive: the picker of where it goes, and what is known
//! of it once Kotton was asked.

use kotton_sdk::fs::TransferDirection;

use crate::choices::Choice;
use crate::drives::Dir;
use crate::screen::Side;
use crate::window::{End, Entry, Window};

/// The picker of where a thing goes, while it is up.
#[derive(Debug)]
pub struct Picker {
    pub way: TransferDirection,
    pub from: Dir,
    pub what: Entry,
    /// The folder of a drive that is open in it, or `None` while it shows the drives.
    pub open: Option<Window>,
}

/// What the picker shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Places {
    pub asks: String,
    /// What the place shown is known by.
    pub at: String,
    /// The drive or the folder that is open. A click on it goes back.
    pub open: Option<String>,
    /// The drives, or the folders in what is open.
    pub rows: Vec<Side>,
    pub end: End,
    pub answers: Vec<Choice>,
}

/// What Kotton was asked to copy or move, which its own word of the transfer does not name.
#[derive(Debug)]
pub struct Sent {
    pub way: TransferDirection,
    pub what: Entry,
    pub from: Dir,
    /// What each drive was called when it was asked.
    pub from_name: String,
    pub to_name: String,
    /// Whether the person stopped it.
    pub is_stopped: bool,
}

impl Sent {
    pub fn moves(&self) -> bool {
        self.way == TransferDirection::MovingAcross
    }
}
