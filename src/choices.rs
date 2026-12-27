// SPDX-License-Identifier: AGPL-3.0-or-later
//! The buttons of the panel under the list, from left to right.
//!
//! They end at the panel's right edge, and each is at least one shared width. `Cancel` is the last
//! of every question and covers the button that asked it, so that a second click in one place
//! never says yes.

use crate::deleted::Panel;
use crate::window::Strip;

/// What a press does to what is selected.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Ask,
    Delete,
    PutBack,
    KeepBoth,
    Cancel,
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

/// What can be done with the selected file, or the open folder.
pub fn listed(strip: Strip) -> &'static [Choice] {
    match strip {
        Strip::About | Strip::Kept(_) => const { &[choice("Delete", "", Does::Ask)] },
        Strip::Asking => const { &[choice("Delete", "primary", Does::Delete), CANCEL] },
        Strip::Gone => &[],
    }
}

/// What can be done with the selected deleted file.
pub fn deleted(panel: Panel) -> &'static [Choice] {
    match panel {
        Panel::About | Panel::Failed(_) => {
            const {
                &[
                    choice("Put back", "", Does::PutBack),
                    choice("Delete now", "", Does::Ask),
                ]
            }
        }
        Panel::Asking => {
            const {
                &[
                    choice("Delete for good", "destructive", Does::Delete),
                    CANCEL,
                ]
            }
        }
        // `Put back` is the second from the right, so this one is as wide as two.
        Panel::Taken => {
            const {
                &[
                    choice("Keep both", "primary", Does::KeepBoth),
                    choice("Cancel", "wide", Does::Cancel),
                ]
            }
        }
        Panel::Gone => &[],
    }
}
