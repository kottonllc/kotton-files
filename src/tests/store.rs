// SPDX-License-Identifier: AGPL-3.0-or-later
//! The files `view` is drawn over in a test, in place of the person's: `a.txt` and a folder,
//! `Notes`. Nothing can be done to them.

use std::cell::{Cell, RefCell};

use kotton_sdk::fs::{KeeperKind, OutsideState, Transfer};

use crate::deleted::Kept;
use crate::drives::{Dir, Drive, Facts, Waiting};
use crate::outside::{At, Standing};
use crate::window::{Entry, Store};

pub struct Tree;

thread_local! {
    /// How many drives there are.
    pub static HELD: Cell<u32> = const { Cell::new(DRIVES) };
    /// Whether two more wait to be added: `Photos`, whose keeper is named, and `Papers`.
    pub static WAITS: Cell<bool> = const { Cell::new(false) };
    /// What the first is called in place of its own name.
    pub static NAMED: Cell<Option<&'static str>> = const { Cell::new(None) };
    /// How `a.txt` stands in another program, if it was asked for.
    pub static OUTSIDE: Cell<Option<OutsideState>> = const { Cell::new(None) };
    /// Whether an ask to open a file in another program is taken.
    pub static TAKES: Cell<bool> = const { Cell::new(false) };
    /// What is answered of a file that was cut short.
    pub static CUT_SHORT: Cell<bool> = const { Cell::new(false) };
    /// Each call, in order, by the name it has in [`Store`].
    pub static CALLS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    /// How many patches were drawn.
    pub static DRAWS: Cell<usize> = const { Cell::new(0) };
    /// For each ask about a file cut short, or for the drives that wait, how many were drawn before it.
    pub static ASKED_AFTER: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

fn note(call: &'static str) {
    CALLS.with_borrow_mut(|calls| calls.push(call));
}

fn no<T>() -> Result<T, String> {
    Err("the host could not do this".to_owned())
}

/// How many drives there are to draw at first.
const DRIVES: u32 = 1;

/// The first drives, of which this device keeps all but the second.
fn drive(n: u32) -> Drive {
    let is_here = n != 2;
    let keeper = if is_here { "Desk PC" } else { "Attic" };
    Drive {
        dir: Dir(n),
        label: "Drive".to_owned(),
        facts: Some(Facts {
            name: NAMED
                .get()
                .filter(|_| n == 1)
                .unwrap_or(["Home", "Household", "Scratch"][n as usize - 1])
                .to_owned(),
            kept_by: if is_here {
                KeeperKind::ThisDevice
            } else {
                KeeperKind::OwnComputer
            },
            keeper: Some(keeper.to_owned()),
        }),
        writes: true,
    }
}

impl Store for Tree {
    fn drives(&self) -> Vec<Drive> {
        note("drives");
        (1..=HELD.get()).map(drive).collect()
    }

    fn available_drives(&self) -> Vec<Waiting> {
        note("available_drives");
        ASKED_AFTER.with_borrow_mut(|asks| asks.push(DRAWS.get()));
        let waiting = |drive, name: &str, keeper: Option<&str>| Waiting {
            drive,
            name: name.to_owned(),
            keeper: keeper.map(str::to_owned),
        };
        let two = || {
            vec![
                waiting(7, "Photos", Some("Harbour")),
                waiting(4, "Papers", None),
            ]
        };
        WAITS.get().then(two).unwrap_or_default()
    }

    fn list(&self, _: Dir, _: &str, _: Option<&str>) -> Result<Vec<Entry>, String> {
        note("list");
        let entry = |path: &str, is_dir| Entry {
            path: path.to_owned(),
            is_dir,
            size: 5,
            modified: None,
        };
        Ok(vec![entry("Notes", true), entry("a.txt", false)])
    }

    fn deleted(&self, dir: Dir, _: Option<&str>, _: usize) -> Result<Vec<Kept>, String> {
        note("deleted");
        Ok(vec![Kept {
            dir,
            id: "id0".to_owned(),
            path: "b.txt".to_owned(),
            size: 5,
            deleted: 0,
            expires: 0,
        }])
    }

    fn make_folder(&self, _: Dir, _: &str) -> Result<(), String> {
        note("make_folder");
        no()
    }

    fn rename(&self, _: Dir, _: &str, _: &str) -> Result<(), String> {
        note("rename");
        Err("already exists".to_owned())
    }

    fn delete(&self, _: Dir, _: &str) -> Result<(), String> {
        note("delete");
        no()
    }

    fn delete_folder(&self, _: Dir, _: &str) -> Result<(), String> {
        note("delete_folder");
        no()
    }

    fn put_back(&self, _: Dir, _: &str, _: Option<&str>) -> Result<bool, String> {
        note("put_back");
        no()
    }

    fn delete_now(&self, _: Dir, _: &str) -> Result<(), String> {
        note("delete_now");
        no()
    }

    fn import_into(&self, _: Dir, _: &str) -> Result<(), String> {
        note("import_into");
        no()
    }

    fn export_copy(&self, _: Dir, _: &[String]) -> Result<(), String> {
        note("export_copy");
        no()
    }

    fn copy_to(&self, _: &At, _: &At) -> Result<(), String> {
        note("copy_to");
        Ok(())
    }

    fn move_to(&self, _: &At, _: &At) -> Result<(), String> {
        note("move_to");
        Ok(())
    }

    fn stop_transfer(&self) -> Result<(), String> {
        note("stop_transfer");
        Ok(())
    }

    fn transfer(&self) -> Option<Transfer> {
        note("transfer");
        None
    }

    fn open_outside(&self, _: &At) -> Result<(), String> {
        note("open_outside");
        if TAKES.get() {
            return Ok(());
        }
        no()
    }

    fn close_outside(&self, _: &At) -> Result<(), String> {
        note("close_outside");
        no()
    }

    fn ask_new_drive(&self) -> Result<(), String> {
        note("ask_new_drive");
        no()
    }

    fn ask_add_drive(&self, _: u32) -> Result<(), String> {
        note("ask_add_drive");
        no()
    }

    fn ask_drive_settings(&self, _: Dir) -> Result<(), String> {
        note("ask_drive_settings");
        no()
    }

    fn outside(&self, dir: Dir) -> Vec<Standing> {
        note("outside");
        let standing = |state| Standing {
            at: At {
                dir,
                path: "a.txt".to_owned(),
            },
            state,
            saves: 0,
            kept_before: false,
            beside: None,
            trouble: None,
        };
        let state = OUTSIDE.get().filter(|_| dir == Dir(1));
        state.map(standing).into_iter().collect()
    }

    fn outside_cut_short(&self) -> bool {
        note("outside_cut_short");
        ASKED_AFTER.with_borrow_mut(|asks| asks.push(DRAWS.get()));
        CUT_SHORT.replace(false)
    }
}

pub fn now() -> u64 {
    0
}
