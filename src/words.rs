// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Files says: sizes, dates, and why something could not be done.

/// What the top of the person's tree is called.
pub const TOP: &str = "Your files";
pub const EMPTY: &str = "Nothing here yet.";
/// What is said of a file that something else deleted first.
pub const GONE: &str = "This file is no longer here.";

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

/// When a file was changed, both times in seconds since the Unix epoch: how long ago for a
/// week, and then the date, with its year if that is not this one.
///
/// A date is in UTC, since nothing tells an app where the person is. A time to come is two
/// clocks that disagree, and reads as now.
pub fn when(modified: u64, now: u64) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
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

/// Why a file is still there, from what the store answered.
pub fn not_deleted(answer: &str) -> &'static str {
    if gone(answer) {
        GONE
    } else if refused(answer) {
        "Files is not allowed to delete this."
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
fn refused(answer: &str) -> bool {
    answer.starts_with("permission denied") || answer.starts_with("no file capability")
}
