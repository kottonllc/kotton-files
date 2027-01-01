// SPDX-License-Identifier: AGPL-3.0-or-later
//! The person's drives, as Kotton says what each is.

use kotton_sdk::fs::{AvailableDrive, DriveFacts, KeeperKind};

/// A drive, by the directory of it that Files holds. The number is Files' own: it goes on being of
/// that drive while Files runs, also where the drive is renamed, and none is given twice. The
/// default is of no drive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dir(pub u32);

impl Dir {
    /// What a row is known by whose drive has it under `of`, since two drives can each have one.
    pub fn row(self, of: &str) -> String {
        format!("{}:{of}", self.0)
    }
}

/// What Kotton says of a drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub name: String,
    pub kept_by: KeeperKind,
    /// The keeper's name, where one was given.
    pub keeper: Option<String>,
}

impl Facts {
    /// Whether this device keeps it.
    pub fn is_here(&self) -> bool {
        self.kept_by == KeeperKind::ThisDevice
    }
}

impl From<DriveFacts> for Facts {
    fn from(told: DriveFacts) -> Facts {
        Facts {
            name: told.name,
            kept_by: told.kept_by,
            keeper: told.keeper,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    pub dir: Dir,
    /// What its directory is called, which is the same for each.
    pub label: String,
    /// `None` where Kotton cannot say now what it is.
    pub facts: Option<Facts>,
    /// Whether Files may write in it.
    pub writes: bool,
}

/// A drive of the person's that is not added on this computer, so Files holds no directory of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    /// What Kotton is asked to add it by.
    pub drive: u32,
    pub name: String,
    /// The keeper's name, where one was given.
    pub keeper: Option<String>,
}

impl From<AvailableDrive> for Waiting {
    fn from(told: AvailableDrive) -> Waiting {
        Waiting {
            drive: told.drive,
            name: told.name,
            keeper: told.keeper,
        }
    }
}

/// What a drive is called. One that Kotton cannot describe goes by its directory's label, and where
/// there are more of those, by its place among all the drives too.
pub fn name(drives: &[Drive], dir: Dir) -> String {
    let Some(at) = drives.iter().position(|drive| drive.dir == dir) else {
        return String::new();
    };
    let Drive { label, facts, .. } = &drives[at];
    match facts {
        Some(facts) => facts.name.clone(),
        None if drives.iter().filter(|d| d.facts.is_none()).count() > 1 => {
            format!("{label} {}", at + 1)
        }
        None => label.clone(),
    }
}

/// For each directory just `read`, which of those `held` is of the same drive, both asked now what
/// they are: the one of its name and keeper. Those of which nothing is told are the same, in the
/// order they are in, where there are as many of them as before.
pub fn same(held: &[Option<Facts>], read: &[Option<Facts>]) -> Vec<Option<usize>> {
    let untold = |of: &[Option<Facts>]| of.iter().filter(|facts| facts.is_none()).count();
    let as_many = untold(held) == untold(read);
    let is_same = |one: &Option<Facts>, other: &Option<Facts>| match (one, other) {
        (Some(one), Some(other)) => {
            (&one.name, one.kept_by, &one.keeper) == (&other.name, other.kept_by, &other.keeper)
        }
        (None, None) => as_many,
        _ => false,
    };
    let mut taken = vec![false; held.len()];
    let mut find = |facts: &Option<Facts>| {
        let at = (0..held.len()).find(|at| !taken[*at] && is_same(&held[*at], facts))?;
        taken[at] = true;
        Some(at)
    };
    read.iter().map(&mut find).collect()
}
