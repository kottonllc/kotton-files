// SPDX-License-Identifier: AGPL-3.0-or-later
//! Moving and copying to another drive.

use super::drives::{two, SCRATCH, SECOND};
use super::*;
use crate::across::Places;
use TransferDirection::{CopyingAcross, MovingAcross};

const MOVES: [&str; 6] = [
    "Rename…",
    "Open externally…",
    "Export…",
    "Move to…",
    "Copy to…",
    "Delete",
];

/// Home, with a folder of two files open, and Scratch, with a folder in a folder.
fn both() -> (Tree, Screen) {
    let tree = two(&["Notes/", A, B, "c.txt"], &["Old/", "Old/Older/", "x.txt"]);
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Folder("Notes".to_owned()));
    (tree, screen)
}

thread_local! {
    static NOW: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Do these in turn, each a second after the last.
fn acts(tree: &Tree, screen: &mut Screen, does: &[Does]) {
    for does in does {
        let now = NOW.get().unwrap_or_else(Instant::now) + Duration::from_secs(1);
        NOW.set(Some(now));
        screen.act(tree, *does, || now);
    }
}

/// Send a row of the open folder into a folder of Scratch.
fn send(tree: &Tree, screen: &mut Screen, row: &str, how: Does) {
    screen.menu(row, 0.0);
    acts(
        tree,
        screen,
        &[how, Does::Into(0), Does::Into(0), Does::Place],
    );
}

fn shown(screen: &Screen) -> (Option<String>, Vec<String>, Vec<&'static str>) {
    let Places {
        open,
        rows,
        answers,
        ..
    } = screen.places().unwrap();
    let rows = rows.into_iter().map(|row| row.name).collect();
    (open, rows, says(&answers))
}

/// It ended so, with one file copied under its own name.
fn over(name: &str, removed: bool) -> TransferOutcome {
    TransferOutcome {
        removed,
        kept_as: Some(name.to_owned()),
        ..ended(1, &[])
    }
}

/// What is said of `row`, sent so, that ended so.
fn end_of(row: &str, how: Does, end: TransferOutcome) -> (String, bool) {
    let (tree, mut screen) = both();
    if !row.contains('/') {
        screen.go(&tree, &Go::Folder(String::new()));
    }
    send(&tree, &mut screen, row, how);
    let way = match how {
        Does::MoveTo => MovingAcross,
        _ => CopyingAcross,
    };
    stands(&tree, &mut screen, way, TransferState::Over(end));
    said(&screen).unwrap()
}

#[test]
fn a_files_menu_offers_move_to_and_copy_to_above_delete() {
    let (_, mut screen) = both();
    assert_eq!(menu(&mut screen, A), (MOVES.to_vec(), vec!["Delete"]));
}

#[test]
fn a_folders_menu_offers_them_too() {
    let (tree, mut screen) = both();
    screen.go(&tree, &Go::Folder(String::new()));
    let offers = vec!["Rename…", "Move to…", "Copy to…", "Delete"];
    assert_eq!(menu(&mut screen, "Notes"), (offers, vec!["Delete"]));
}

#[test]
fn trash_offers_neither() {
    let (tree, mut screen) = both();
    tree.keep(A);
    screen.go(&tree, &Go::Deleted);
    assert_eq!(menu(&mut screen, ID0).0, ["Put back", "Delete"]);
    acts(&tree, &mut screen, &[Does::MoveTo]);
    assert_eq!(screen.places(), None);
}

#[test]
fn neither_is_offered_with_one_drive_or_while_a_transfer_runs() {
    let (_, mut screen) = notes();
    assert_eq!(menu(&mut screen, A).0, OPENS, "one drive");

    let (tree, mut screen) = both();
    tree.drives.borrow_mut()[1].writes = false;
    screen.look(&tree, false);
    assert_eq!(menu(&mut screen, A).0, OPENS, "and one that is only read");

    let (tree, mut screen) = both();
    let running = TransferState::Running(3);
    stands(&tree, &mut screen, BringingIn, running);
    let offers = ["Rename…", "Open externally…", "Delete"];
    assert_eq!(menu(&mut screen, A).0, offers);
    screen.go(&tree, &Go::Folder(String::new()));
    assert_eq!(menu(&mut screen, "Notes").0, ["Rename…", "Delete"]);
}

#[test]
fn a_file_open_externally_is_not_offered_move_to() {
    let (tree, mut screen) = both();
    for state in [OutsideState::Open, OutsideState::Saving] {
        stand_outside(&tree, &mut screen, &[(A, state, None)]);
        let offers = ["Done editing", "Export…", "Copy to…", "Delete"];
        assert_eq!(menu(&mut screen, A).0, offers);
        acts(&tree, &mut screen, &[Does::MoveTo]);
        assert_eq!(screen.places(), None);
    }
}

#[test]
fn only_a_copy_is_offered_from_a_drive_that_is_only_read() {
    let (tree, mut screen) = both();
    tree.drives.borrow_mut()[0].writes = false;
    screen.look(&tree, false);
    let offers = ["Open externally…", "Export…", "Copy to…", "Delete"];
    assert_eq!(menu(&mut screen, A).0, offers);
    acts(&tree, &mut screen, &[Does::MoveTo]);
    assert_eq!(screen.places(), None);
    screen.go(&tree, &Go::Folder(String::new()));
    assert_eq!(menu(&mut screen, "Notes").0, ["Copy to…", "Delete"]);
}

#[test]
fn move_to_lists_every_drive_but_the_rows() {
    let (mut tree, _) = both();
    tree.others.extend([super::tree(&[]), super::tree(&[])]);
    let household = drive(Dir(3), here("Household"));
    tree.drives.borrow_mut().push(household);
    let locked = Drive {
        writes: false,
        ..drive(Dir(4), here("Locked"))
    };
    tree.drives.borrow_mut().push(locked);
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Folder("Notes".to_owned()));
    for (how, asks) in [
        (Does::MoveTo, "Move “a.txt” to"),
        (Does::CopyTo, "Copy “a.txt” to"),
    ] {
        screen.menu(A, 0.0);
        let asked = calls(&tree, || screen.act(&tree, how, Instant::now));
        assert!(
            asked.is_empty(),
            "it is drawn with nothing asked: {asked:?}"
        );
        assert_eq!(screen.places().unwrap().asks, asks);
        let drives = vec![SCRATCH.to_owned(), "Household".to_owned()];
        assert_eq!(shown(&screen), (None, drives, vec!["Cancel"]));
        assert!(screen.escape());
    }
}

#[test]
fn the_picker_goes_into_a_folder_and_back() {
    let (tree, mut screen) = both();
    screen.menu(A, 0.0);
    acts(&tree, &mut screen, &[Does::MoveTo]);
    let drives = shown(&screen);
    let answers = vec!["Cancel", "Move here"];
    let at = |open: &str, rows: &[&str]| {
        let rows = rows.iter().map(|row| row.to_string()).collect();
        (Some(open.to_owned()), rows, answers.clone())
    };
    let read = calls(&tree, || acts(&tree, &mut screen, &[Does::Into(0)]));
    assert_eq!(read, ["list"]);
    assert_eq!(shown(&screen), at(SCRATCH, &["Old"]), "and no file");
    acts(&tree, &mut screen, &[Does::Into(0)]);
    assert_eq!(shown(&screen), at("Old", &["Older"]));
    acts(&tree, &mut screen, &[Does::Into(0)]);
    assert_eq!(shown(&screen), at("Older", &[]));
    acts(&tree, &mut screen, &[Does::Back]);
    assert_eq!(shown(&screen), at("Old", &["Older"]));
    acts(&tree, &mut screen, &[Does::Back, Does::Back]);
    assert_eq!(shown(&screen), drives);
    assert_eq!(screen.window.folder(), "Notes", "the window stays");
}

#[test]
fn a_long_or_unread_folder_in_the_picker_can_be_read_on() {
    let folders: Vec<String> = (0..STEP + 1).map(|n| format!("{n:04}/")).collect();
    let mut paths: Vec<&str> = folders.iter().map(String::as_str).collect();
    let files: Vec<String> = (0..STEP).map(|n| format!("f{n}")).collect();
    paths.extend(files.iter().map(String::as_str));
    let tree = two(&["a.txt"], &paths);
    let mut screen = started(&tree);
    screen.menu("a.txt", 0.0);
    tree.others[0].broken.set(Some("no"));
    acts(&tree, &mut screen, &[Does::CopyTo, Does::Into(0)]);
    let places = screen.places().unwrap();
    assert!(places.rows.is_empty() && matches!(places.end, End::Trouble(_)));
    // Tab reaches Try again, and Show more once there are rows.
    let stops = |screen: &Screen| screen.stop() == Some(Does::More);
    screen.tab(false);
    assert!(screen.tab(false) && stops(&screen));
    tree.others[0].broken.set(None);
    acts(&tree, &mut screen, &[Does::More]);
    assert!(stops(&screen));
    let places = screen.places().unwrap();
    assert_eq!((places.rows.len(), places.end), (STEP, End::More));
    acts(&tree, &mut screen, &[Does::More]);
    assert!(!stops(&screen));
    let places = screen.places().unwrap();
    assert_eq!((places.rows.len(), places.end), (STEP + 1, End::All));
}

#[test]
fn the_picker_leaves_a_drive_that_goes() {
    let (tree, mut screen) = both();
    screen.menu(A, 0.0);
    acts(&tree, &mut screen, &[Does::MoveTo, Does::Into(0)]);
    let scratch = tree.drives.borrow_mut().pop().unwrap();
    screen.told_drives(&tree);
    assert_eq!(shown(&screen).0, None);
    tree.drives.borrow_mut()[0] = scratch;
    screen.told_drives(&tree);
    assert_eq!(screen.places(), None, "the drive of the row went");
}

#[test]
fn move_here_waits_before_it_takes_a_yes() {
    let start = Instant::now();
    for (how, asked) in [
        (Does::MoveTo, "move 1:Notes/a.txt to 2:"),
        (Does::CopyTo, "copy 1:Notes/a.txt to 2:"),
    ] {
        let (tree, mut screen) = both();
        let at = |ms| move || start + Duration::from_millis(ms);
        screen.menu(A, 0.0);
        screen.act(&tree, how, at(0));
        // Nothing waits to open a drive, and what it opened waits.
        screen.act(&tree, Does::Into(0), at(100));
        let open = shown(&screen);
        for does in [Does::Into(0), Does::Back, Does::Place] {
            screen.act(&tree, does, at(599));
            assert_eq!(shown(&screen), open, "{does:?}");
        }
        assert!(tree.transfers.borrow().is_empty());
        screen.act(&tree, Does::Place, at(600));
        assert_eq!(screen.places(), None);
        assert_eq!(*tree.transfers.borrow(), [asked]);
    }
}

#[test]
fn escape_and_cancel_close_the_picker_and_ask_nothing() {
    let (tree, mut screen) = both();
    for is_open in [false, true] {
        for escapes in [false, true] {
            screen.menu(A, 0.0);
            acts(&tree, &mut screen, &[Does::MoveTo]);
            if is_open {
                acts(&tree, &mut screen, &[Does::Into(0)]);
            }
            if escapes {
                assert!(screen.escape());
            } else {
                screen.act(&tree, Does::Cancel, Instant::now);
            }
            assert_eq!(screen.places(), None);
        }
    }
    assert!(tree.transfers.borrow().is_empty() && lines(&screen).is_empty());
}

#[test]
fn tab_goes_through_the_picker_alone_while_it_is_up() {
    let (tree, mut screen) = both();
    screen.menu(A, 0.0);
    acts(&tree, &mut screen, &[Does::MoveTo]);
    let mut round = |tree: &Tree, does: &[Does]| {
        for stop in does {
            assert!(screen.tab(false));
            assert_eq!(screen.stop(), Some(*stop));
        }
        acts(tree, &mut screen, &[Does::Into(0)]);
        assert_eq!(screen.stop(), None);
    };
    round(&tree, &[Does::Into(0), Does::Cancel, Does::Into(0)]);
    let open = [Does::Back, Does::Into(0), Does::Cancel, Does::Place];
    round(&tree, &open);
}

#[test]
fn the_foot_says_it_is_working_and_cancel_stops_it() {
    for (how, way, says) in [
        (Does::MoveTo, MovingAcross, "Moving “Notes” to Scratch…"),
        (Does::CopyTo, CopyingAcross, "Copying “Notes” to Scratch…"),
    ] {
        let (tree, mut screen) = both();
        screen.go(&tree, &Go::Folder(String::new()));
        send(&tree, &mut screen, "Notes", how);
        // It is said with the answer to the click, before Kotton says anything.
        let is_working = |screen: &Screen, says: &str| {
            assert_eq!(said(screen), fine(says));
            assert!(screen.foot().stops && !screen.imports());
        };
        is_working(&screen, says);
        screen.look(&tree, false);
        is_working(&screen, says);
        stands(&tree, &mut screen, way, TransferState::Running(0));
        is_working(&screen, says);
        for (left, count) in [(2, " (2 files left)"), (1, " (1 file left)")] {
            stands(&tree, &mut screen, way, TransferState::Running(left));
            is_working(&screen, &format!("{says}{count}"));
        }

        // A stop that comes too late changes nothing.
        tree.unasked.set(Some("no transfer is running"));
        screen.act(&tree, Does::StopTransfer, Instant::now);
        assert!(screen.foot().stops);
        tree.unasked.set(None);
        screen.act(&tree, Does::StopTransfer, Instant::now);
        assert_eq!(tree.transfers.borrow().last().unwrap(), "stop");
        assert!(!screen.foot().stops, "it is stopped once");
        let end = ended(
            0,
            &[
                (A, LeftOutReason::NotReached),
                (B, LeftOutReason::NotReached),
            ],
        );
        stands(&tree, &mut screen, way, TransferState::Over(end));
        assert_eq!(said(&screen), fine("Stopped. “Notes” is still in Home."));
        assert!(screen.imports());
        screen.press(&tree, "c.txt");
        assert_eq!(said(&screen), None);
    }
}

/// A folder on its way to Scratch, with two files left.
fn on_its_way() -> (Tree, Screen) {
    let (tree, mut screen) = both();
    screen.go(&tree, &Go::Folder(String::new()));
    send(&tree, &mut screen, "Notes", Does::MoveTo);
    stands(&tree, &mut screen, MovingAcross, TransferState::Running(2));
    (tree, screen)
}

fn has_left(tree: &Tree, files: u32) {
    *tree.transfer.borrow_mut() = Some(Transfer {
        direction: MovingAcross,
        state: TransferState::Running(files),
    });
}

#[test]
fn the_count_falls_when_kotton_says_so() {
    let (tree, mut screen) = on_its_way();
    let says = "Moving “Notes” to Scratch…";
    assert_eq!(said(&screen), fine(&format!("{says} (2 files left)")));
    has_left(&tree, 1);
    let read = calls(&tree, || {
        assert!(screen.told(&tree), "it is drawn");
        assert!(!screen.told(&tree), "and once");
    });
    assert_eq!(read, ["transfer", "transfer"], "nothing is listed for it");
    assert_eq!(said(&screen), fine(&format!("{says} (1 file left)")));
}

#[test]
fn a_click_asks_nothing_of_a_transfer() {
    let (tree, mut screen) = on_its_way();
    let was = said(&screen);
    has_left(&tree, 1);
    let asked = calls(&tree, || {
        screen.press(&tree, "c.txt");
        assert!(!screen.after_click(&tree));
    });
    assert!(asked.is_empty(), "{asked:?}");
    assert_eq!(said(&screen), was);
}

#[test]
fn a_moved_row_leaves_and_the_window_stays() {
    let (tree, mut screen) = both();
    screen.press(&tree, A);
    send(&tree, &mut screen, A, Does::MoveTo);
    tree.paths.borrow_mut().retain(|path| path != A);
    let end = TransferState::Over(over("a.txt", true));
    stands(&tree, &mut screen, MovingAcross, end);
    assert_eq!(names(&screen.window), ["b.txt"]);
    assert_eq!(
        (screen.window.dir(), screen.window.folder()),
        (FIRST, "Notes")
    );
    let moved = "Moved “a.txt” to Scratch.\nThe original is in Home’s Trash for 30 days.";
    assert_eq!(lines(&screen), [moved], "and not that it is gone");

    // Where the person went to the other drive meanwhile, it is a row there.
    send(&tree, &mut screen, B, Does::CopyTo);
    screen.go(&tree, &Go::Drive(SECOND));
    tree.others[0].paths.borrow_mut().push("b.txt".to_owned());
    let end = TransferState::Over(over("b.txt", false));
    stands(&tree, &mut screen, CopyingAcross, end);
    assert_eq!(names(&screen.window), ["Old", "b.txt", "x.txt"]);
}

#[test]
fn a_folder_that_moves_while_it_is_open_shows_the_one_it_was_in() {
    let (tree, mut screen) = both();
    screen.go(&tree, &Go::Folder(String::new()));
    send(&tree, &mut screen, "Notes", Does::MoveTo);
    screen.go(&tree, &Go::Folder("Notes".to_owned()));
    *tree.paths.borrow_mut() = vec!["c.txt".to_owned()];
    let end = TransferState::Over(over("Notes", true));
    stands(&tree, &mut screen, MovingAcross, end);
    assert_eq!(screen.window.folder(), "");
    assert_eq!(names(&screen.window), ["c.txt"]);
}

#[test]
fn a_move_that_ended_as_a_copy_says_so() {
    let copied = "“a.txt” was copied to Scratch. It is still in Home as well.";
    let (says, _) = end_of(A, Does::MoveTo, over("a.txt", false));
    assert_eq!(says, copied);

    // A folder is there under its name also where files of it are not.
    let some = |copied| TransferOutcome {
        kept_as: Some("Notes".to_owned()),
        ..ended(copied, &[(A, LeftOutReason::TooLarge)])
    };
    let part = "Copied 1 of 2 files in “Notes” to Scratch.\n\
        1 could not be copied: “a.txt” is too large.";
    let still = format!("{part}\n“Notes” is still in Home.");
    assert_eq!(end_of("Notes", Does::MoveTo, some(1)), (still, true));
    let part = (part.to_owned(), true);
    assert_eq!(end_of("Notes", Does::CopyTo, some(1)), part);
}

#[test]
fn a_copy_says_where_it_went_and_the_name_it_has() {
    let copied = "Copied “a.txt” to Scratch.";
    let end = end_of(A, Does::CopyTo, over("a.txt", false));
    assert_eq!(end, (copied.to_owned(), false));
    let beside = "There was a “a.txt” there already, so this one is “a (2).txt”.";
    let end = end_of(A, Does::CopyTo, over("a (2).txt", false));
    assert_eq!(end, (format!("{copied}\n{beside}"), false));
    // Nothing of an empty folder is in Trash.
    let empty = TransferOutcome {
        copied: 0,
        ..over("Notes", true)
    };
    let end = end_of("Notes", Does::MoveTo, empty);
    assert_eq!(end, ("Moved “Notes” to Scratch.".to_owned(), false));
}

#[test]
fn what_did_not_arrive_says_why_and_that_it_is_where_it_was() {
    use LeftOutReason::{NameNotUsable, NotReached, NotReadable, NotWritten, TooLarge};
    for (row, why, says) in [
        (A, NotWritten, "“a.txt” could not be written to Scratch."),
        (A, NotReadable, "“a.txt” could not be read."),
        (A, TooLarge, "“a.txt” is too large."),
        (A, NameNotUsable, "“a.txt” has a name Kotton can’t use."),
        // Which file it was is not always named.
        ("Notes", NotReached, "“Notes” could not be copied."),
    ] {
        let end = end_of(row, Does::MoveTo, ended(0, &[(A, why)]));
        assert_eq!(end, (format!("{says} It is still in Home."), true));
    }
    // The file that stopped a folder is named, and the folder itself where it was that.
    for (at, why, says) in [
        (
            A,
            NotWritten,
            "“a.txt” could not be written to Scratch. “Notes” is",
        ),
        (A, NotReadable, "“a.txt” could not be read. “Notes” is"),
        (
            "/Notes",
            NotWritten,
            "“Notes” could not be written to Scratch. It is",
        ),
        ("/Notes", NotReadable, "“Notes” could not be read. It is"),
    ] {
        let left = [(B, NotReached), (at, why)];
        let end = end_of("Notes", Does::MoveTo, ended(0, &left));
        assert_eq!(end, (format!("{says} still in Home."), true));
    }
}

#[test]
fn an_ask_that_kotton_refuses_is_said() {
    for (how, answer, says) in [
        (Does::MoveTo, "no", "This could not be moved."),
        (Does::CopyTo, "no", "This could not be copied."),
        (
            Does::MoveTo,
            "permission denied: no",
            "Files is not allowed to move this there.",
        ),
        (
            Does::CopyTo,
            "permission denied: no",
            "Files is not allowed to copy this there.",
        ),
    ] {
        let (tree, mut screen) = both();
        tree.unasked.set(Some(answer));
        send(&tree, &mut screen, A, how);
        assert_eq!(said(&screen), trouble(says));
        assert!(!screen.foot().stops && screen.imports());
    }
    // One that is refused once it was taken is said in Kotton's words.
    let end = TransferOutcome {
        refused: Some("Close it there first.".to_owned()),
        picked: false,
        ..ended(0, &[])
    };
    let end = end_of(A, Does::MoveTo, end);
    assert_eq!(end, ("Close it there first.".to_owned(), true));
}

#[test]
fn a_cut_short_move_is_said_at_the_next_start() {
    let rest = "Everything is still in the drive it came from; part of a copy may be in the other.";
    for (direction, what) in [(MovingAcross, "move"), (CopyingAcross, "copy")] {
        let (tree, _) = both();
        let end = TransferOutcome {
            cut_short: true,
            ..ended(0, &[])
        };
        let state = TransferState::Over(end);
        *tree.transfer.borrow_mut() = Some(Transfer { direction, state });
        let mut screen = started(&tree);
        let says = format!("The last {what} was cut short. {rest}");
        assert_eq!(said(&screen), trouble(&says));
        screen.go(&tree, &Go::Folder(String::new()));
        screen.look(&tree, false);
        assert_eq!(said(&screen), None);
    }
}

#[test]
fn the_words_name_no_keeper() {
    let sources = [
        include_str!("../across.rs"),
        include_str!("../words.rs"),
        include_str!("../view.rs"),
        include_str!("../choices.rs"),
        include_str!("../screen.rs"),
    ];
    // What is between quotes is what can be read.
    let is_code = |line: &&str| !line.trim_start().starts_with("//");
    for line in sources.iter().flat_map(|s| s.lines()).filter(is_code) {
        for said in line.split('"').skip(1).step_by(2) {
            // A name in braces is of the code.
            let words = said.split('{').map(|s| s.rsplit('}').next().unwrap());
            let said = words.collect::<String>().to_lowercase();
            for word in ["vault", "keeper", "storage", "mailbox"] {
                assert!(!said.contains(word), "{said}");
            }
        }
    }
}
