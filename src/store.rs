// SPDX-License-Identifier: AGPL-3.0-or-later
//! The person's files, asked of Kotton through the kit.

use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

use kotton_sdk::fs::{self, Directory, OutsideFile, PutBackAsk, Transfer, TransferDirection};

use crate::deleted::Kept;
use crate::drives::{same, Dir, Drive, Facts, Waiting};
use crate::outside::{At, Standing};
use crate::window::{Entry, Store, PAGE};
use crate::words;

const _: () = assert!(PAGE == fs::LIST_MAX as usize);

/// The directories this app was given, one on each drive.
///
/// What goes wrong is printed in words' own sentences: the answer itself can quote a path, and
/// a name the person keeps is not for a log.
pub struct Tree;

#[derive(Default)]
struct Held {
    dirs: Vec<(Dir, Directory)>,
    /// The last number given to a drive.
    last: u32,
}

thread_local! {
    static HELD: RefCell<Held> = RefCell::default();
}

fn facts(dir: &Directory) -> Option<Facts> {
    fs::drive(dir).map(Facts::from)
}

/// Do that with the directory of a drive.
fn with<T>(dir: Dir, does: impl FnOnce(&Directory) -> T) -> Option<T> {
    HELD.with_borrow(|held| {
        let (_, directory) = held.dirs.iter().find(|(of, _)| *of == dir)?;
        Some(does(directory))
    })
}

const NOT_HELD: &str = "this drive is not held";

/// Ask that of the directory of a drive.
fn ask<T>(dir: Dir, asks: impl FnOnce(&Directory) -> Result<T, String>) -> Result<T, String> {
    with(dir, asks).unwrap_or_else(|| Err(NOT_HELD.to_owned()))
}

/// Ask that of the directories of two drives.
fn ask_both(
    from: Dir,
    to: Dir,
    asks: impl FnOnce(&Directory, &Directory) -> Result<(), String>,
) -> Result<(), String> {
    with(from, |from| ask(to, |to| asks(from, to))).unwrap_or_else(|| Err(NOT_HELD.to_owned()))
}

impl Store for Tree {
    // A directory goes on being of its drive, so one held before is kept in place of the new one
    // that is the same drive, and what is asked of it cannot go to another.
    fn drives(&self) -> Vec<Drive> {
        let read = fs::preopens();
        let told: Vec<_> = read.iter().map(facts).collect();
        HELD.with_borrow_mut(|held| {
            let was: Vec<_> = held.dirs.iter().map(|(_, dir)| facts(dir)).collect();
            let mut before: Vec<_> = held.dirs.drain(..).map(Some).collect();
            let mut drives = Vec::new();
            for ((new, facts), at) in read.into_iter().zip(&told).zip(same(&was, &told)) {
                let (dir, directory) = at.and_then(|at| before[at].take()).unwrap_or_else(|| {
                    held.last += 1;
                    (Dir(held.last), new)
                });
                drives.push(Drive {
                    dir,
                    label: directory.label(),
                    writes: directory.writable(),
                    facts: facts.clone(),
                });
                held.dirs.push((dir, directory));
            }
            drives
        })
    }

    fn available_drives(&self) -> Vec<Waiting> {
        let waiting = fs::available_drives().into_iter();
        waiting.map(Waiting::from).collect()
    }

    fn list(&self, dir: Dir, folder: &str, after: Option<&str>) -> Result<Vec<Entry>, String> {
        let page = ask(dir, |root| root.list_entries(folder, after, fs::LIST_MAX));
        let page =
            page.inspect_err(|e| eprintln!("files: list-entries: {}", words::not_listed(e)))?;
        Ok(page
            .into_iter()
            .map(|e| Entry {
                path: e.name,
                is_dir: e.is_dir,
                size: e.size,
                modified: e.modified,
            })
            .collect())
    }

    fn make_folder(&self, dir: Dir, folder: &str) -> Result<(), String> {
        ask(dir, |root| root.create_dir(folder)).inspect_err(|e| {
            if !words::taken_name(e) {
                eprintln!("files: create-dir: {}", words::NOT_MADE);
            }
        })
    }

    // A refusal that is about the name says it, so only that there was one is printed.
    fn rename(&self, dir: Dir, path: &str, name: &str) -> Result<(), String> {
        ask(dir, |root| fs::rename(root, path, name))
            .inspect_err(|_| eprintln!("files: rename: {}", words::NOT_RENAMED))
    }

    fn delete(&self, dir: Dir, file: &str) -> Result<(), String> {
        ask(dir, |root| root.delete_file(file))
            .inspect_err(|e| eprintln!("files: delete-file: {}", words::not_deleted(e, false)))
    }

    fn delete_folder(&self, dir: Dir, folder: &str) -> Result<(), String> {
        ask(dir, |root| root.delete_dir(folder))
            .inspect_err(|e| eprintln!("files: delete-dir: {}", words::not_deleted(e, true)))
    }

    // Not printed when it is refused: that is how Files learns it may not, and not a fault.
    fn deleted(&self, dir: Dir, after: Option<&str>, limit: usize) -> Result<Vec<Kept>, String> {
        let page = ask(dir, |root| root.list_deleted(after, limit as u32));
        Ok(page
            .inspect_err(|e| {
                if !words::refused(e) {
                    eprintln!("files: list-deleted: {}", words::deleted_not_listed(e));
                }
            })?
            .into_iter()
            .map(|file| Kept {
                dir,
                id: file.id,
                path: file.name,
                size: file.size,
                deleted: file.deleted,
                expires: file.expires,
            })
            .collect())
    }

    fn put_back(&self, dir: Dir, id: &str, other_name: Option<&str>) -> Result<bool, String> {
        let file = PutBackAsk {
            id: id.to_owned(),
            other_name: other_name.map(str::to_owned),
        };
        ask(dir, |root| root.put_back(&[file]))
            .map(|left| left.is_empty())
            .inspect_err(|e| eprintln!("files: put-back: {}", words::not_put_back(e)))
    }

    fn delete_now(&self, dir: Dir, id: &str) -> Result<(), String> {
        ask(dir, |root| root.delete_now(&[id.to_owned()]))
            .inspect_err(|e| eprintln!("files: delete-now: {}", words::not_deleted(e, false)))
    }

    fn import_into(&self, dir: Dir, folder: &str) -> Result<(), String> {
        let way = TransferDirection::BringingIn;
        ask(dir, |root| fs::import_into(root, folder))
            .inspect_err(|e| eprintln!("files: import-into: {}", words::not_asked(e, way)))
    }

    fn export_copy(&self, dir: Dir, files: &[String]) -> Result<(), String> {
        let way = TransferDirection::SavingOut;
        ask(dir, |root| fs::export_copy(root, files))
            .inspect_err(|e| eprintln!("files: export-copy: {}", words::not_asked(e, way)))
    }

    fn copy_to(&self, what: &At, to: &At) -> Result<(), String> {
        let way = TransferDirection::CopyingAcross;
        ask_both(what.dir, to.dir, |from, into| {
            fs::copy_to(from, &what.path, into, &to.path)
        })
        .inspect_err(|e| eprintln!("files: copy-to: {}", words::not_asked(e, way)))
    }

    fn move_to(&self, what: &At, to: &At) -> Result<(), String> {
        let way = TransferDirection::MovingAcross;
        ask_both(what.dir, to.dir, |from, into| {
            fs::move_to(from, &what.path, into, &to.path)
        })
        .inspect_err(|e| eprintln!("files: move-to: {}", words::not_asked(e, way)))
    }

    fn stop_transfer(&self) -> Result<(), String> {
        fs::stop_transfer().inspect_err(|_| eprintln!("files: stop-transfer: nothing to stop"))
    }

    fn transfer(&self) -> Option<Transfer> {
        fs::transfer()
    }

    fn open_outside(&self, at: &At) -> Result<(), String> {
        ask(at.dir, |root| fs::open_outside(root, &at.path))
            .inspect_err(|_| eprintln!("files: open-outside: not asked"))
    }

    fn close_outside(&self, at: &At) -> Result<(), String> {
        ask(at.dir, |root| fs::close_outside(root, &at.path))
            .inspect_err(|_| eprintln!("files: close-outside: not closed"))
    }

    fn ask_new_drive(&self) -> Result<(), String> {
        fs::ask_new_drive().inspect_err(|_| eprintln!("files: ask-new-drive: not asked"))
    }

    fn ask_add_drive(&self, drive: u32) -> Result<(), String> {
        fs::ask_add_drive(drive).inspect_err(|_| eprintln!("files: ask-add-drive: not asked"))
    }

    fn ask_drive_settings(&self, dir: Dir) -> Result<(), String> {
        ask(dir, fs::ask_drive_settings)
            .inspect_err(|_| eprintln!("files: ask-drive-settings: not asked"))
    }

    fn outside(&self, dir: Dir) -> Vec<Standing> {
        let files = with(dir, fs::outside_status).unwrap_or_default();
        let standing = |file: OutsideFile| Standing {
            at: At {
                dir,
                path: file.path,
            },
            state: file.state,
            saves: file.saves,
            kept_before: file.kept_before,
            beside: file.beside,
            trouble: file.trouble,
        };
        files.into_iter().map(standing).collect()
    }

    fn outside_cut_short(&self) -> bool {
        // Whichever directory is asked, it answers for them all.
        HELD.with_borrow(|held| {
            let first = held.dirs.first();
            first.is_some_and(|(_, dir)| fs::outside_cut_short(dir))
        })
    }
}

/// Now, in seconds since the Unix epoch.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}
