// SPDX-License-Identifier: AGPL-3.0-or-later
//! The person's files, asked of Kotton through the kit.

use std::time::{SystemTime, UNIX_EPOCH};

use kotton_sdk::fs::{self, OutsideFile, PutBackAsk, Transfer, TransferDirection};

use crate::deleted::Kept;
use crate::outside::{At, Dir, Standing};
use crate::window::{Entry, Store, PAGE};
use crate::words;

const _: () = assert!(PAGE == fs::LIST_MAX as usize);

/// The one tree this app was given.
///
/// What goes wrong is printed in words' own sentences: the answer itself can quote a path, and
/// a name the person keeps is not for a log.
pub struct Tree;

impl Store for Tree {
    fn list(&self, folder: &str, after: Option<&str>) -> Result<Vec<Entry>, String> {
        let page = fs::on_root(|root| root.list_entries(folder, after, fs::LIST_MAX));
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

    fn is_folder(&self, path: &str) -> bool {
        fs::on_root(|root| root.list_entries(path, None, 1)).is_ok()
    }

    fn delete(&self, file: &str) -> Result<(), String> {
        fs::on_root(|root| root.delete_file(file))
            .inspect_err(|e| eprintln!("files: delete-file: {}", words::not_deleted(e, false)))
    }

    fn delete_folder(&self, folder: &str) -> Result<(), String> {
        fs::on_root(|root| root.delete_dir(folder))
            .inspect_err(|e| eprintln!("files: delete-dir: {}", words::not_deleted(e, true)))
    }

    // Not printed when it is refused: that is how Files learns it may not, and not a fault.
    fn deleted(&self, after: Option<&str>, limit: usize) -> Result<Vec<Kept>, String> {
        let page = fs::on_root(|root| root.list_deleted(after, limit as u32));
        Ok(page
            .inspect_err(|e| {
                if !words::refused(e) {
                    eprintln!("files: list-deleted: {}", words::deleted_not_listed(e));
                }
            })?
            .into_iter()
            .map(|file| Kept {
                id: file.id,
                path: file.name,
                size: file.size,
                deleted: file.deleted,
                expires: file.expires,
            })
            .collect())
    }

    fn put_back(&self, id: &str, other_name: Option<&str>) -> Result<bool, String> {
        let ask = PutBackAsk {
            id: id.to_owned(),
            other_name: other_name.map(str::to_owned),
        };
        fs::on_root(|root| root.put_back(&[ask]))
            .map(|left| left.is_empty())
            .inspect_err(|e| eprintln!("files: put-back: {}", words::not_put_back(e)))
    }

    fn delete_now(&self, id: &str) -> Result<(), String> {
        fs::on_root(|root| root.delete_now(&[id.to_owned()]))
            .inspect_err(|e| eprintln!("files: delete-now: {}", words::not_deleted(e, false)))
    }

    fn import_into(&self, folder: &str) -> Result<(), String> {
        let way = TransferDirection::BringingIn;
        fs::on_root(|root| fs::import_into(root, folder))
            .inspect_err(|e| eprintln!("files: import-into: {}", words::not_asked(e, way)))
    }

    fn export_copy(&self, files: &[String]) -> Result<(), String> {
        let way = TransferDirection::SavingOut;
        fs::on_root(|root| fs::export_copy(root, files))
            .inspect_err(|e| eprintln!("files: export-copy: {}", words::not_asked(e, way)))
    }

    fn transfer(&self) -> Option<Transfer> {
        fs::transfer()
    }

    fn open_outside(&self, at: &At) -> Result<(), String> {
        let Dir::Root = at.dir;
        fs::on_root(|root| fs::open_outside(root, &at.path))
            .inspect_err(|_| eprintln!("files: open-outside: not asked"))
    }

    fn close_outside(&self, at: &At) -> Result<(), String> {
        let Dir::Root = at.dir;
        fs::on_root(|root| fs::close_outside(root, &at.path))
            .inspect_err(|_| eprintln!("files: close-outside: not closed"))
    }

    fn outside(&self) -> Vec<Standing> {
        // With no directory nothing was asked for.
        let files = fs::with_root(fs::outside_status).unwrap_or_default();
        let standing = |file: OutsideFile| Standing {
            at: At {
                dir: Dir::Root,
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
        fs::with_root(fs::outside_cut_short).unwrap_or(false)
    }
}

/// Now, in seconds since the Unix epoch.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}
