// SPDX-License-Identifier: AGPL-3.0-or-later
//! The person's files, asked of Kotton through the kit.

use std::time::{SystemTime, UNIX_EPOCH};

use kotton_sdk::fs;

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

    fn delete(&self, file: &str) -> Result<(), String> {
        fs::on_root(|root| root.delete_file(file))
            .inspect_err(|e| eprintln!("files: delete-file: {}", words::not_deleted(e)))
    }
}

/// Now, in seconds since the Unix epoch.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}
