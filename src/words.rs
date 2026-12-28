// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Files says: sizes, dates, and why something could not be done.

use kotton_sdk::fs::{KeeperKind, LeftOut, LeftOutReason, TransferDirection, TransferOutcome};

use crate::deleted::Kept;
use crate::drives::Facts;
use crate::outside::At;

/// All that the window says where the person has no drive.
pub const NO_DRIVES: &str = "No drives yet.";
pub const EMPTY: &str = "Nothing here yet.";
/// What the screen of deleted files is called.
pub const DELETED: &str = "Trash";
pub const NOTHING_DELETED: &str = "Trash is empty.";
/// What is said of a file that something else deleted first.
pub const GONE: &str = "This file is no longer here.";

/// Who keeps a drive, as its row in the sidebar says it.
pub fn kept_by(drive: &Facts) -> String {
    match (drive.kept_by, &drive.keeper) {
        (KeeperKind::ThisDevice, _) => "Only on this computer".to_owned(),
        (_, Some(keeper)) => format!("Kept by {keeper}"),
        (KeeperKind::OwnComputer, None) => "Kept by your computer".to_owned(),
        (KeeperKind::Host, None) => "Kept by a host".to_owned(),
    }
}

/// Who keeps the open drive, as its heading says it.
pub fn keeps(drive: &Facts) -> String {
    match (drive.kept_by, &drive.keeper) {
        (KeeperKind::ThisDevice, Some(keeper)) => format!("{keeper}, this computer"),
        (KeeperKind::ThisDevice, None) => "This computer".to_owned(),
        (_, Some(keeper)) => format!("{keeper} keeps it"),
        (KeeperKind::OwnComputer, None) => "Your computer keeps it".to_owned(),
        (KeeperKind::Host, None) => "A host keeps it".to_owned(),
    }
}

/// How many places hold all of a drive.
pub fn copies(n: u32) -> String {
    if n == 1 {
        "1 copy".to_owned()
    } else {
        format!("{n} copies")
    }
}

/// The most characters of a deleted file's folder that its row says. The limit is fixed, because
/// Files cannot measure its column. A place of up to `PLACE_MAX` characters is shown whole.
pub const PLACE_MAX: usize = 14;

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
    cut(&short)
}

/// At most [`PLACE_MAX`] characters of a drive's name or a place, with "…" where that is not all.
pub fn cut(name: &str) -> String {
    if name.chars().count() <= PLACE_MAX {
        return name.to_owned();
    }
    let start: String = name.chars().take(PLACE_MAX - 1).collect();
    format!("{start}…")
}

/// What is asked before a file or a folder is deleted, and what comes of it. What is kept of a
/// folder is the files that were in it. `open` is whether it, or a file in it, is open in another
/// program.
pub fn delete(name: &str, is_dir: bool, open: bool) -> (String, &'static str) {
    let says = match (is_dir, open) {
        (false, false) => "It stays in Trash for 30 days.",
        (true, false) => "Its files stay in Trash for 30 days.",
        (false, true) => "It’s open externally. Later saves won’t come back.",
        (true, true) => "A file in it is open externally. Later saves won’t come back.",
    };
    (format!("Delete “{name}”?"), says)
}

/// What is asked before a deleted file is deleted for good.
pub fn delete_now(name: &str) -> (String, &'static str) {
    (format!("Delete “{name}” now?"), "This can’t be undone.")
}

/// What is asked where a deleted file cannot go back. What is there now can be under its name, or
/// where its folder was. A file of no folder goes back to its `drive`.
pub fn taken(file: &Kept, drive: &str) -> (String, &'static str) {
    let place = match file.place() {
        "" => drive,
        place => place,
    };
    (
        format!(
            "“{}” can’t go back to “{}”: something else is there now.",
            file.name(),
            place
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

/// One line at the bottom of the window: of a transfer, or of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The name of the file it is about, or how a transfer went.
    pub says: String,
    /// What follows that, or none.
    pub more: String,
    /// Whether `more` is drawn as why something was not done.
    pub problem: bool,
    /// Where the file it is about is, if it is about one.
    pub of: Option<At>,
}

impl Line {
    /// The same line, about the file that is there.
    pub fn of(self, at: &At) -> Line {
        Line {
            of: Some(at.clone()),
            ..self
        }
    }
}

/// What the row of a file says while the person is being asked whether to open it.
pub const ASKING: &str = "Waiting for your answer";
/// What the mark of a file that is open in another program is called.
pub const OPEN: &str = "Open externally";
/// What its row says in place of the mark while a save of it comes in.
pub const SAVING: &str = "Saving…";
/// What follows the name of such a file at the bottom of the window.
pub const IS_OPEN: &str = "is open externally";

/// What stands there instead where several are.
pub fn open_count(n: usize) -> String {
    format!("{n} files open externally")
}

/// Why nothing is deleted while the person is being asked about a file.
pub const ANSWER_FIRST: &str = "Answer Kotton’s question first.";
/// Why nothing more is deleted while a delete waits for a file to end in another program.
pub const FIRST_DELETE: &str = "Finish the first delete.";

/// Why nothing is deleted where a file did not end as it should in another program.
pub fn not_ended(is_dir: bool) -> &'static str {
    if is_dir {
        "Kotton could not finish with a file in this folder, so nothing was deleted."
    } else {
        "Kotton could not finish with this file, so nothing was deleted."
    }
}

/// What is said where the file had changed here, so that an edit was saved under another name.
pub fn beside(name: &str, beside: &str) -> Line {
    let says = format!("“{name}” changed here too. Your edit is saved as “{beside}”.");
    news(&says, String::new())
}

/// What is said of a file's first save brought back, once the version from before is in Trash.
pub const SAVED: &str = "Saved. The earlier version is in Trash.";
/// What is said once a file is no longer open in another program.
pub const DONE: &str = "Later saves in the other program won’t come back.";

/// What is said at the start after a lock, or Kotton quitting or stopping, closed a file that was
/// open in another program. Kotton names no file.
pub const CUT_SHORT: &str =
    "A file open externally was closed when Kotton locked or stopped. Check your last save.";

/// Why a file of a kind that is not opened in another program is not.
pub const KIND_REFUSED: &str = "Kotton can’t open this kind of file externally. Export it instead.";

/// Why Kotton was not asked to open a file in another program, from what was answered to the ask.
pub fn not_opened(answer: &str) -> &'static str {
    if refused(answer) {
        "Files is not allowed to open this externally."
    } else if answer.starts_with("over the limit: ") {
        "Eight files are open externally. Choose Done editing on one first."
    } else if answer == "Kotton does not open this kind of file in another program" {
        KIND_REFUSED
    } else {
        "This file couldn’t be opened externally."
    }
}

/// Something that went as it should.
pub fn news(says: &str, more: String) -> Line {
    Line {
        says: says.to_owned(),
        more,
        problem: false,
        of: None,
    }
}

/// Why a file is not closed, from what was answered to Done editing.
pub fn not_closed(answer: &str) -> &'static str {
    if answer == "not open outside" {
        "This file is no longer open externally."
    } else {
        "Kotton could not finish with this file. Choose Done editing again."
    }
}

/// The last part of a path.
pub fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}

/// How many characters of a name's end a row keeps where the name does not fit.
const ENDING: usize = 10;

/// A name in two, for a row that has no room for it: a start that can be cut, and the ending that
/// is kept. A name not much longer than that ending is not cut in two.
pub fn halves(name: &str) -> Option<(&str, &str)> {
    let all = name.chars().count();
    let (at, _) = name.char_indices().nth(all.checked_sub(ENDING)?)?;
    (all >= 2 * ENDING).then(|| name.split_at(at))
}

/// What is said of a selected file whose copy a program held after it was done with.
pub const HELD: &str =
    "A program is still using this file’s copy. Close it there and Kotton removes it.";

/// The most files a transfer names as left out.
pub const LEFT_OUT_NAMED: usize = 64;

/// `1 file`, or `n files`.
fn files(n: u32) -> String {
    if n == 1 {
        "1 file".to_owned()
    } else {
        format!("{n} files")
    }
}

pub fn copying(way: TransferDirection, n: u32) -> Line {
    let doing = match way {
        TransferDirection::BringingIn => "Importing",
        TransferDirection::SavingOut => "Exporting",
    };
    news(&format!("{doing} {}…", files(n)), String::new())
}

/// How a transfer ended. Of one where the person picked nothing there is nothing to say.
pub fn copied(way: TransferDirection, end: &TransferOutcome) -> Option<Line> {
    let imports = way == TransferDirection::BringingIn;
    if let Some(why) = &end.refused {
        return Some(trouble("", why.clone()));
    }
    if end.cut_short {
        return Some(if imports {
            trouble(
                "The last import was cut short.",
                "Some files may be missing.".to_owned(),
            )
        } else {
            trouble(
                "The last export was cut short.",
                "Some copies may be missing.".to_owned(),
            )
        });
    }
    if !end.picked {
        return None;
    }

    let done = if imports { "Imported" } else { "Exported" };
    let mut more = Vec::new();
    let says = if end.left_out_count == 0 {
        more.push(
            match (imports, end.copied) {
                (true, 1) => "The original is still on your computer.",
                (true, _) => "The originals are still on your computer.",
                (false, 1) => {
                    "The copy is outside Kotton: not sealed, and it won’t follow changes here."
                }
                (false, _) => {
                    "The copies are outside Kotton: not sealed, and they won’t follow changes here."
                }
            }
            .to_owned(),
        );
        format!("{done} {}.", files(end.copied))
    } else {
        let of = end.copied.saturating_add(end.left_out_count);
        let (stopped, left) = left_out(imports, end);
        let after = if stopped { ", then stopped:" } else { "." };
        more = left;
        format!("{done} {} of {of}{after}", end.copied)
    };
    more.extend(match (end.kept_both, imports) {
        (0, _) => None,
        (1, true) => Some("1 had a name already here and was kept as “name (2)”.".to_owned()),
        (1, false) => Some("1 had a name already there and was saved as “name (2)”.".to_owned()),
        (n, true) => Some(format!(
            "{n} had names already here and were kept as “name (2)”."
        )),
        (n, false) => Some(format!(
            "{n} had names already there and were saved as “name (2)”."
        )),
    });
    Some(Line {
        says,
        more: more.join(" "),
        problem: end.left_out_count > 0,
        of: None,
    })
}

/// Something that was not done, and why.
pub fn trouble(says: &str, more: String) -> Line {
    Line {
        says: says.to_owned(),
        more,
        problem: true,
        of: None,
    }
}

/// Whether the transfer stopped where it was going, and a sentence for each way that files were
/// left out. The name of an export is where the file is in the tree, and its last part is said.
fn left_out(imports: bool, end: &TransferOutcome) -> (bool, Vec<String>) {
    let name = |file: &LeftOut| format!("“{}”", last(&file.name));
    let unnamed = end.left_out_count.saturating_sub(end.left_out.len() as u32);
    let mut said = Vec::new();
    let stopped = end
        .left_out
        .iter()
        .find(|file| file.why == LeftOutReason::NotWritten);
    if let Some(at) = stopped {
        said.push(if imports {
            format!(
                "Kotton could not keep {}. This device may be out of space.",
                name(at)
            )
        } else {
            format!(
                "{} could not be written. The place you picked may be full.",
                name(at)
            )
        });
    }

    let mut not_reached = 0;
    let mut each = Vec::new();
    for file in &end.left_out {
        let why = match file.why {
            LeftOutReason::NotWritten => continue,
            LeftOutReason::NotReached => {
                not_reached += 1;
                continue;
            }
            LeftOutReason::TooLarge => "is too large",
            LeftOutReason::NotAFile => "is not a file",
            LeftOutReason::NotReadable => "could not be read",
            LeftOutReason::NameNotUsable if imports => "has a name Kotton can’t use",
            LeftOutReason::NameNotUsable => "has a name this computer can’t use",
        };
        each.push(format!("{} {why}", name(file)));
    }
    // Where a transfer stopped and no more could be named, the rest are the ones after it.
    // Otherwise a file with no name here is one whose name could not be written.
    let mut others = each.len() as u32;
    if stopped.is_some() && end.left_out.len() >= LEFT_OUT_NAMED {
        not_reached += unnamed;
    } else if unnamed > 0 {
        others += unnamed;
        if !each.is_empty() {
            each.push(format!("and {unnamed} more"));
        }
    }
    match not_reached {
        0 => {}
        1 => said.push("1 was not reached.".to_owned()),
        n => said.push(format!("{n} were not reached.")),
    }
    if others > 0 {
        let not_done = if imports { "brought in" } else { "exported" };
        let named = if each.is_empty() { "" } else { ": " };
        said.push(format!(
            "{others} could not be {not_done}{named}{}.",
            each.join("; ")
        ));
    }
    (stopped.is_some(), said)
}

/// Why no transfer was asked for, from what was answered to the ask.
pub fn not_asked(answer: &str, way: TransferDirection) -> &'static str {
    match (way, refused(answer)) {
        (TransferDirection::BringingIn, true) => "Files is not allowed to import files here.",
        (TransferDirection::BringingIn, false) => "Nothing could be imported.",
        (TransferDirection::SavingOut, true) => "Files is not allowed to export this.",
        (TransferDirection::SavingOut, false) => "This file could not be exported.",
    }
}

/// What is said where none was.
pub fn unasked(answer: &str, way: TransferDirection) -> Line {
    trouble("", not_asked(answer, way).to_owned())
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
