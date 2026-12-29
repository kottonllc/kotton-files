// SPDX-License-Identifier: AGPL-3.0-or-later
//! A row whose name is being changed, in a field in its place.

use std::time::{Duration, Instant};

use crate::outside::At;
use crate::words;

/// The one row that is being renamed.
#[derive(Clone, Debug, PartialEq)]
pub struct Renaming {
    pub at: At,
    /// What the field was last said to hold. It is never drawn into the field, which could undo what
    /// was typed since.
    name: String,
    /// Why Kotton did not take that name, and when it said so.
    refused: Option<(String, Instant)>,
}

impl Renaming {
    pub fn of(at: At) -> Renaming {
        let name = words::last(&at.path).to_owned();
        Renaming {
            at,
            name,
            refused: None,
        }
    }

    /// The name that the row has, which the field starts with.
    pub fn was(&self) -> &str {
        words::last(&self.at.path)
    }

    /// The name to ask for, where that is another.
    pub fn new_name(&self) -> Option<&str> {
        let is_new = !self.name.trim().is_empty() && self.name != self.was();
        is_new.then_some(&*self.name)
    }

    /// Why the name in the field was not taken.
    pub fn refused(&self) -> Option<&str> {
        self.refused.as_ref().map(|(why, _)| why.as_str())
    }

    /// Whether it was refused less than `soon` before `now`.
    pub fn is_just_refused(&self, now: Instant, soon: Duration) -> bool {
        let is_soon = |(_, at): &(String, Instant)| now.duration_since(*at) < soon;
        self.refused.as_ref().is_some_and(is_soon)
    }

    pub fn refuse(&mut self, why: String, now: Instant) {
        self.refused = Some((why, now));
    }

    /// The field holds this now. Says whether that took a refusal away.
    pub fn typed(&mut self, name: String) -> bool {
        let is_other = name != self.name;
        self.name = name;
        is_other && self.refused.take().is_some()
    }
}
