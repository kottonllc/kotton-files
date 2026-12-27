// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Files says: sizes, dates, and why something could not be done.

use crate::deleted::Kept;

/// What the top of the person's tree is called.
pub const TOP: &str = "Your files";
pub const EMPTY: &str = "Nothing here yet.";
/// What the screen of deleted files is called.
pub const DELETED: &str = "Recently deleted";
pub const NOTHING_DELETED: &str = "Nothing deleted. Files you delete are kept here for 30 days.";
/// What is said of a file that something else deleted first.
pub const GONE: &str = "This file is no longer here.";

/// The most characters of a deleted file's folder that its row says. The limit is fixed, because
/// Files cannot measure its column. A place of up to `PLACE_MAX` characters is shown whole.
pub const PLACE_MAX: usize = 20;

/// Where a deleted file was, as its row says it. A place of at most [`PLACE_MAX`] characters is
/// shown whole. A longer one of more than one folder becomes "…/" and its last folder. If that,
/// or a single folder, is still longer than [`PLACE_MAX`] characters, its first `PLACE_MAX - 1`
/// characters are kept and "…" is added.
pub fn short_place(place: &str) -> String {
    if place.chars().count() <= PLACE_MAX {
        return place.to_owned();
    }
    let short = match place.rsplit_once('/') {
        Some((_, last)) => format!("…/{last}"),
        None => place.to_owned(),
    };
    if short.chars().count() <= PLACE_MAX {
        return short;
    }
    let start: String = short.chars().take(PLACE_MAX - 1).collect();
    format!("{start}…")
}

/// What is asked before a file or a folder is deleted, and what comes of it. What is kept of a
/// folder is the files that were in it.
pub fn delete(name: &str, is_dir: bool) -> (String, &'static str) {
    if is_dir {
        (
            format!("Delete “{name}” and everything in it?"),
            "Its files move to Recently deleted and are kept for 30 days.",
        )
    } else {
        (
            format!("Delete “{name}”?"),
            "It moves to Recently deleted and is kept for 30 days.",
        )
    }
}

/// What is asked before a deleted file is deleted for good.
pub fn delete_now(name: &str) -> (String, &'static str) {
    (
        format!("Delete “{name}” for good?"),
        "This can’t be undone. It is removed from this device now, and from your other devices \
         when they next sync. If you use a host, it keeps its sealed copy for now.",
    )
}

/// What is asked where a deleted file cannot go back. What is there now can be under its name, or
/// where its folder was.
pub fn taken(file: &Kept) -> (String, &'static str) {
    (
        format!(
            "“{}” can’t go back to “{}”: something else is there now.",
            file.name(),
            file.place()
        ),
        "Keep both tries to put it back under a second name.",
    )
}

/// The `n`th name for a file whose own is taken: `letter (2).pdf`. What follows the last dot
/// stays last, and a dot that begins a name is part of it.
pub fn another(name: &str, n: u32) -> String {
    match name.rsplit_once('.') {
        Some((stem, kind)) if !stem.is_empty() => format!("{stem} ({n}).{kind}"),
        _ => format!("{name} ({n})"),
    }
}

/// How long ago a file was deleted, both times in seconds since the Unix epoch. A day is
/// twenty-four hours, since nothing tells an app when the person's own begins.
pub fn deleted(at: u64, now: u64) -> String {
    match now.saturating_sub(at) / DAY {
        0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        days => format!("{days} days ago"),
    }
}

/// How long until a deleted file goes for good, a part of a day counted as one.
pub fn left(expires: u64, now: u64) -> String {
    match expires.saturating_sub(now).div_ceil(DAY) {
        0 => "Gone today".to_owned(),
        1 => "1 day left".to_owned(),
        days => format!("{days} days left"),
    }
}

/// Everything about a deleted file that its row says, for a window with no room for it all.
pub fn about_deleted(file: &Kept, now: u64) -> String {
    format!(
        "{} · {} · Deleted {} · {}",
        file.place(),
        size(file.size),
        deleted(file.deleted, now).to_lowercase(),
        left(file.expires, now)
    )
}

/// A size in decimal units, as other systems print beside a file: `820 bytes`, `2.3 MB`.
pub fn size(bytes: u64) -> String {
    match bytes {
        1 => return "1 byte".to_owned(),
        0..=999 => return format!("{bytes} bytes"),
        _ => {}
    }
    let mut unit = 1000u128;
    for name in ["kB", "MB", "GB"] {
        // In tenths, rounded before the unit is chosen, so that none reads `1000.0`.
        let tenths = (u128::from(bytes) * 10 + unit / 2) / unit;
        if tenths < 10_000 {
            return format!("{}.{} {name}", tenths / 10, tenths % 10);
        }
        unit *= 1000;
    }
    let tenths = (u128::from(bytes) * 10 + unit / 2) / unit;
    format!("{}.{} TB", tenths / 10, tenths % 10)
}

const DAY: u64 = 24 * 60 * 60;

/// When a file was changed, both times in seconds since the Unix epoch: how long ago for a
/// week, and then the date, with its year if that is not this one.
///
/// A date is in UTC, since nothing tells an app where the person is. A time to come is two
/// clocks that disagree, and reads as now.
pub fn when(modified: u64, now: u64) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    let ago = now.saturating_sub(modified);
    let some = |n: u64, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one} ago")
        } else {
            format!("{n} {many} ago")
        }
    };
    match ago {
        0..MINUTE => "Just now".to_owned(),
        MINUTE..HOUR => some(ago / MINUTE, "min", "min"),
        HOUR..DAY => some(ago / HOUR, "hour", "hours"),
        _ if ago < 7 * DAY => some(ago / DAY, "day", "days"),
        _ => {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let (year, month, day) = date(modified / DAY);
            let month = MONTHS[month as usize];
            if year == date(now / DAY).0 {
                format!("{month} {day}")
            } else {
                format!("{month} {day}, {year}")
            }
        }
    }
}

/// The year, the month from 0 and the day of the month, `days` after the epoch began.
fn date(days: u64) -> (u64, u64, u64) {
    // Counted in eras of 400 years, each beginning on the first of March, so that a leap day
    // is the last day of its year.
    let days = days + 719_468;
    let era = days / 146_097;
    let of_era = days % 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let from_march = (5 * of_year + 2) / 153;
    let day = of_year - (153 * from_march + 2) / 5 + 1;
    let month = (from_march + 2) % 12;
    (era * 400 + year + u64::from(month < 2), month, day)
}

/// Why a folder is not listed, from what the store answered.
pub fn not_listed(answer: &str) -> &'static str {
    if refused(answer) {
        "Files is not allowed to look in this folder."
    } else if answer.starts_with("over the limit: ") {
        "This folder is over the limit of what Files can list."
    } else {
        "This folder could not be opened."
    }
}

/// Why the deleted files are not listed, from what the store answered.
pub fn deleted_not_listed(answer: &str) -> &'static str {
    if refused(answer) {
        "Files is not allowed to see what was deleted."
    } else {
        "What was deleted could not be read."
    }
}

pub const NOT_PUT_BACK: &str = "This file could not be put back.";

/// Why a deleted file was not put back, from what the store answered.
pub fn not_put_back(answer: &str) -> &'static str {
    if refused(answer) {
        "Files is not allowed to put this back."
    } else {
        NOT_PUT_BACK
    }
}

/// Why a file or a folder is still there, from what the store answered.
pub fn not_deleted(answer: &str, is_dir: bool) -> &'static str {
    if gone(answer) {
        GONE
    } else if refused(answer) {
        "Files is not allowed to delete this."
    } else if is_dir {
        "This folder could not be deleted."
    } else {
        "This file could not be deleted."
    }
}

/// Whether the answer to a delete is that there was no such file.
pub fn gone(answer: &str) -> bool {
    answer == "not found"
}

/// Whether the answer is that this app may not: the contract's words, or the kit's for an
/// app that was given no files at all.
pub fn refused(answer: &str) -> bool {
    answer.starts_with("permission denied") || answer.starts_with("no file capability")
}
