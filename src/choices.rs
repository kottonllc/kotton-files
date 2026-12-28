// SPDX-License-Identifier: AGPL-3.0-or-later
//! The buttons of the panel under the list, from left to right.
//!
//! They end at the panel's right edge, and go on to a second line where there is no room for one.
//! Each is at least one shared width, and `Cancel` is the last of every question.

use std::time::Duration;

use crate::deleted::Panel;
use crate::window::Strip;

/// How long a question has been asked before it takes a yes, so that the second click of a double
/// click never says it, wherever the buttons are.
pub const WAIT: Duration = Duration::from_millis(500);

/// What a press does to what is selected, or to the open folder.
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub says: &'static str,
    /// The class that dresses it, beside `button`.
    pub class: &'static str,
    pub does: Does,
}

const fn choice(says: &'static str, class: &'static str, does: Does) -> Choice {
    Choice { says, class, does }
}

const CANCEL: Choice = choice("Cancel", "", Does::Cancel);

/// What can be done with the selected file, or the open folder. Whether it `exports` is
/// [`Screen::exports`](crate::screen::Screen::exports), and what it does `outside` is
/// [`Screen::outside`](crate::screen::Screen::outside).
pub fn listed(strip: Strip, exports: bool, outside: Option<Does>) -> Vec<Choice> {
    match strip {
        Strip::About | Strip::Kept(_) => {
            let export = exports.then_some(choice("Export", "", Does::Export));
            let outside = outside.map(|does| match does {
                Does::CloseOutside => choice("Done editing", "", does),
                _ => choice("Open externally…", "", Does::OpenOutside),
            });
            let delete = choice("Delete", "", Does::Ask);
            export.into_iter().chain(outside).chain([delete]).collect()
        }
        Strip::Asking => vec![choice("Delete", "primary", Does::Delete), CANCEL],
        Strip::Gone => Vec::new(),
    }
}

/// What can be done with the selected deleted file.
pub fn deleted(panel: Panel) -> Vec<Choice> {
    match panel {
        Panel::About | Panel::Failed(_) => vec![
            choice("Put back", "", Does::PutBack),
            choice("Delete now", "", Does::Ask),
        ],
        Panel::Asking => vec![
            choice("Delete for good", "destructive", Does::Delete),
            CANCEL,
        ],
        Panel::Taken => vec![choice("Keep both", "primary", Does::KeepBoth), CANCEL],
        Panel::Gone => Vec::new(),
    }
}
