// SPDX-License-Identifier: AGPL-3.0-or-later
//! The files `view` is drawn over in a test, in place of the person's: `a.txt` and a folder,
//! `Notes`. Nothing can be done to them.

use std::cell::{Cell, RefCell};

use kotton_sdk::fs::{OutsideState, Transfer};

use crate::deleted::Kept;
use crate::outside::{At, Dir, Standing};
use crate::window::{Entry, Store};

pub struct Tree;

thread_local! {
    /// How `a.txt` stands in another program, if it was asked for.
    pub static OUTSIDE: Cell<Option<OutsideState>> = const { Cell::new(None) };
    /// What is answered of a file that was cut short.
    pub static CUT_SHORT: Cell<bool> = const { Cell::new(false) };
    /// How many patches were drawn.
    pub static DRAWS: Cell<usize> = const { Cell::new(0) };
    /// For each ask about a file cut short, how many were drawn before it.
    pub static ASKED_AFTER: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

fn no<T>() -> Result<T, String> {
    Err("the host could not do this".to_owned())
}

impl Store for Tree {
    fn list(&self, _: &str, _: Option<&str>) -> Result<Vec<Entry>, String> {
        let entry = |path: &str, is_dir| Entry {
            path: path.to_owned(),
            is_dir,
            size: 5,
            modified: None,
        };
        Ok(vec![entry("Notes", true), entry("a.txt", false)])
    }

    fn deleted(&self, _: Option<&str>, _: usize) -> Result<Vec<Kept>, String> {
        Ok(vec![Kept {
            id: "id0".to_owned(),
            path: "b.txt".to_owned(),
            size: 5,
            deleted: 0,
            expires: 0,
        }])
    }

    fn is_folder(&self, _: &str) -> bool {
        false
    }

    fn delete(&self, _: &str) -> Result<(), String> {
        no()
    }

    fn delete_folder(&self, _: &str) -> Result<(), String> {
        no()
    }

    fn put_back(&self, _: &str, _: Option<&str>) -> Result<bool, String> {
        no()
    }

    fn delete_now(&self, _: &str) -> Result<(), String> {
        no()
    }

    fn import_into(&self, _: &str) -> Result<(), String> {
        no()
    }

    fn export_copy(&self, _: &[String]) -> Result<(), String> {
        no()
    }

    fn transfer(&self) -> Option<Transfer> {
        None
    }

    fn open_outside(&self, _: &At) -> Result<(), String> {
        no()
    }

    fn close_outside(&self, _: &At) -> Result<(), String> {
        no()
    }

    fn outside(&self) -> Vec<Standing> {
        let standing = |state| Standing {
            at: At {
                dir: Dir::Root,
                path: "a.txt".to_owned(),
            },
            state,
            saves: 0,
            kept_before: false,
            beside: None,
            trouble: None,
        };
        OUTSIDE.get().map(standing).into_iter().collect()
    }

    fn outside_cut_short(&self) -> bool {
        ASKED_AFTER.with_borrow_mut(|asks| asks.push(DRAWS.get()));
        CUT_SHORT.replace(false)
    }
}

pub fn now() -> u64 {
    0
}
