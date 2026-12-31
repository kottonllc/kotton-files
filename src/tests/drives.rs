// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Files does over more than one drive.

use super::*;
use crate::drives::{same, Waiting};

pub(super) const SECOND: Dir = Dir(2);
const THIRD: Dir = Dir(3);

/// Two drives that this device keeps, `Home` and `Scratch`, with these paths.
pub(super) fn two(first: &[&str], second: &[&str]) -> Tree {
    let mut tree = tree(first);
    tree.others = vec![super::tree(second)];
    tree.drives.borrow_mut().push(drive(SECOND, here(SCRATCH)));
    tree
}

pub(super) const SCRATCH: &str = "Scratch";

/// The drive of each call that is of one while that is done.
fn of(tree: &Tree, does: impl FnOnce()) -> Vec<(&'static str, Dir)> {
    tree.of.take();
    does();
    tree.of.take()
}

/// Delete a file of a drive at a time.
fn keep_at(tree: &Tree, path: &str, at: u64) {
    tree.now.set(at);
    tree.keep(path);
}

fn trash(screen: &Screen) -> Vec<(u32, &str)> {
    let rows = screen.deleted.as_ref().unwrap().rows().iter();
    rows.map(|file| (file.dir.0, file.path.as_str())).collect()
}

fn names_in(screen: &Screen) -> Vec<String> {
    let rows = screen.sidebar().into_iter();
    rows.map(|side| side.name).collect()
}

fn facts(kept_by: KeeperKind, keeper: Option<&str>) -> Facts {
    Facts {
        name: "Household".to_owned(),
        kept_by,
        keeper: keeper.map(str::to_owned),
    }
}

#[test]
fn the_sidebar_is_the_drives_in_the_order_given() {
    let tree = two(&["Documents/"], &[]);
    let attic = facts(KeeperKind::OwnComputer, Some("Attic"));
    tree.drives
        .borrow_mut()
        .insert(0, drive(THIRD, Some(attic)));
    let tree = Tree {
        others: vec![super::tree(&[]), super::tree(&[])],
        ..tree
    };
    let screen = started(&tree);
    let rows: Vec<_> = screen
        .sidebar()
        .into_iter()
        .map(|side| (side.name, side.says.unwrap_or_default(), side.to, side.here))
        .collect();
    let here = "Only on this computer";
    let row = |name: &str, says: &str, to, here| (name.to_owned(), says.to_owned(), to, here);
    assert_eq!(
        rows,
        [
            row("Household", "Hosted by Attic", Go::Drive(THIRD), true),
            row(HOME, here, Go::Drive(FIRST), false),
            row(SCRATCH, here, Go::Drive(SECOND), false),
            row(words::DELETED, "", Go::Deleted, false),
        ]
    );
}

#[test]
fn a_drive_with_no_facts_is_a_row_with_no_readouts() {
    let tree = tree(&["a.txt"]);
    tree.drives.borrow_mut()[0].facts = None;
    let screen = started(&tree);
    let side = &screen.sidebar()[0];
    assert_eq!((side.name.as_str(), &side.says), ("Drive", &None));
    assert_eq!(names(&screen.window), ["a.txt"], "its files are reached");
}

#[test]
fn two_such_rows_do_not_read_alike() {
    let tree = two(&[], &[]);
    let home = tree.drives.borrow()[0].facts.clone();
    tree.drives.borrow_mut()[0].facts = None;
    let mut screen = started(&tree);
    assert_eq!(names_in(&screen), ["Drive", SCRATCH, words::DELETED]);
    tree.drives.borrow_mut()[1].facts = None;
    screen.look(&tree, false);
    assert_eq!(names_in(&screen), ["Drive 1", "Drive 2", words::DELETED]);
    tree.drives.borrow_mut()[0].facts = home;
    screen.look(&tree, false);
    assert_eq!(names_in(&screen), [HOME, "Drive", words::DELETED]);
}

#[test]
fn a_drive_a_host_keeps_says_hosted_by() {
    use KeeperKind::{Host, OwnComputer, ThisDevice};
    let tree = tree(&[]);
    let mut screen = started(&tree);
    for (kept_by, keeper, says) in [
        (ThisDevice, Some("Desk PC"), "Only on this computer"),
        (OwnComputer, Some("Attic"), "Hosted by Attic"),
        (Host, Some("Harbour"), "Hosted by Harbour"),
        (ThisDevice, None, "Only on this computer"),
        (OwnComputer, None, "Hosted by your computer"),
        (Host, None, "Hosted by someone else’s computer"),
    ] {
        tree.drives.borrow_mut()[0].facts = Some(facts(kept_by, keeper));
        screen.look(&tree, false);
        assert_eq!(screen.sidebar()[0].says.as_deref(), Some(says));
    }
}

#[test]
fn a_listing_is_asked_of_the_open_drive_alone() {
    let tree = two(&["Notes/", A], &["Notes/", B]);
    let mut screen = started(&tree);
    let asked = of(&tree, || screen.go(&tree, &Go::Drive(SECOND)));
    assert_eq!(asked, [("list", SECOND)]);
    let asked = of(&tree, || screen.press(&tree, "Notes"));
    assert_eq!(asked, [("list", SECOND)]);
    assert_eq!(names(&screen.window), ["b.txt"]);
    // A drive opens at its top, whatever was open in the other.
    screen.go(&tree, &Go::Drive(FIRST));
    assert_eq!(screen.window.folder(), "");
    assert_eq!(sidebar(&screen)[0], row(HOME, true));
}

#[test]
fn a_click_on_a_row_of_any_drive_asks_nothing() {
    let tree = two(&["a.txt"], &["a.txt"]);
    let mut screen = started(&tree);
    screen.press(&tree, "a.txt");
    screen.go(&tree, &Go::Drive(SECOND));
    let now = Instant::now();
    let made = calls(&tree, || {
        screen.click(&tree, "a.txt", || now);
        screen.after_click(&tree);
    });
    assert!(made.is_empty(), "{made:?}");
}

#[test]
fn a_delete_is_asked_of_the_rows_drive() {
    let tree = two(&["a.txt", "Notes/"], &["a.txt", "Notes/", B]);
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Drive(SECOND));
    screen.press(&tree, "a.txt");
    let asked = of(&tree, || say_yes(&tree, &mut screen, Does::Ask));
    assert_eq!(asked, [("delete", SECOND)]);
    menu(&mut screen, "Notes");
    let asked = of(&tree, || say_yes(&tree, &mut screen, Does::Ask));
    assert_eq!(asked, [("delete_folder", SECOND)]);
    assert!(tree.kept.borrow().is_empty());
    assert_eq!(tree.others[0].kept.borrow().len(), 2);
}

#[test]
fn a_delete_that_waits_is_made_in_its_own_drive() {
    let tree = two(&["a.txt"], &["a.txt"]);
    let mut screen = started(&tree);
    let stand = |state| {
        let at = At {
            dir: SECOND,
            path: "a.txt".to_owned(),
        };
        *tree.outside.borrow_mut() = vec![Standing {
            at,
            state,
            saves: 0,
            kept_before: false,
            beside: None,
            trouble: None,
        }];
    };
    stand(OutsideState::Open);
    screen.look(&tree, false);
    screen.press(&tree, "a.txt");
    screen.act(&tree, Does::Ask, Instant::now);
    let says = "It stays in Trash for 30 days.";
    assert_eq!(screen.question().unwrap().says, says, "the other is open");
    screen.go(&tree, &Go::Drive(SECOND));
    screen.press(&tree, "a.txt");
    say_yes(&tree, &mut screen, Does::Ask);

    // The person goes to the drive that has a file of that path too, and it stays.
    screen.go(&tree, &Go::Drive(FIRST));
    let asked = of(&tree, || _ = screen.after_click(&tree));
    assert_eq!(asked, [("outside", SECOND)], "where it may never be told");
    stand(OutsideState::Closed);
    let asked = of(&tree, || _ = screen.told_outside(&tree));
    let all = [("outside", FIRST), ("outside", SECOND), ("delete", SECOND)];
    assert_eq!(asked, all, "and the open folder is not listed for it");
    assert_eq!(names(&screen.window), ["a.txt"]);
    assert!(tree.others[0].paths.borrow().is_empty());
}

#[test]
fn import_is_asked_of_the_open_drive_and_export_of_the_rows() {
    let tree = two(&["Notes/"], &["Notes/", A]);
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Drive(SECOND));
    screen.press(&tree, "Notes");
    let asked = of(&tree, || {
        screen.act(&tree, Does::Import, Instant::now);
        screen.press(&tree, A);
        screen.act(&tree, Does::Export, Instant::now);
    });
    assert_eq!(asked, [("import_into", SECOND), ("export_copy", SECOND)]);
    let named = ["into \"Notes\"", "out [\"Notes/a.txt\"]"];
    assert_eq!(*tree.transfers.borrow(), named);
}

#[test]
fn a_second_transfer_is_not_asked_while_one_in_another_drive_runs() {
    let tree = two(&["a.txt"], &["a.txt"]);
    let mut screen = started(&tree);
    screen.act(&tree, Does::Import, Instant::now);
    for state in [TransferState::Choosing, TransferState::Running(2)] {
        stands(&tree, &mut screen, BringingIn, state);
        screen.go(&tree, &Go::Drive(SECOND));
        screen.act(&tree, Does::Import, Instant::now);
        assert_eq!(tree.transfers.borrow().len(), 1);
    }
    let words = "Importing 2 files…";
    assert_eq!(said(&screen), fine(words), "whichever drive is open");
    assert!(!screen.imports());

    // Its files are not in the open drive, so that is not listed.
    let over = TransferState::Over(ended(2, &[]));
    let asked = of(&tree, || stands(&tree, &mut screen, BringingIn, over));
    assert!(asked.is_empty(), "{asked:?}");
    assert!(said(&screen).unwrap().0.starts_with("Imported 2 files."));
}

/// `a.txt` is open outside in both drives.
fn open_in_two() -> (Tree, Screen) {
    let tree = two(&["a.txt"], &["a.txt"]);
    let mut screen = started(&tree);
    let standing = |dir| Standing {
        at: At {
            dir,
            path: "a.txt".to_owned(),
        },
        state: OutsideState::Open,
        saves: 0,
        kept_before: false,
        beside: None,
        trouble: None,
    };
    *tree.outside.borrow_mut() = vec![standing(FIRST), standing(SECOND)];
    screen.told_outside(&tree);
    (tree, screen)
}

#[test]
fn the_same_path_open_outside_in_two_drives_is_two_rows() {
    let (tree, mut screen) = open_in_two();
    let open = screen.foot().open;
    let rows: Vec<_> = open
        .iter()
        .map(|at| (at.path.as_str(), screen.name_among(at.dir).unwrap()))
        .collect();
    let (home, scratch) = (HOME.to_owned(), SCRATCH.to_owned());
    assert_eq!(rows, [("a.txt", home), ("a.txt", scratch)]);
    assert_ne!(open[0].dir.row("a.txt"), open[1].dir.row("a.txt"));

    // Each stands for itself.
    tree.outside.borrow_mut()[0].state = OutsideState::Closed;
    screen.told_outside(&tree);
    let (first, second) = (Some(OutsideState::Closed), Some(OutsideState::Open));
    assert_eq!(screen.stands_outside("a.txt"), first);
    screen.go(&tree, &Go::Drive(SECOND));
    assert_eq!(screen.stands_outside("a.txt"), second);
}

#[test]
fn done_editing_is_asked_of_the_drive_the_file_was_opened_in() {
    let (tree, mut screen) = open_in_two();
    let open = screen.foot().open;
    let asked = of(&tree, || screen.done(&tree, &open[1]));
    assert_eq!(asked, [("close_outside", SECOND)], "from the strip");
    screen.press(&tree, "a.txt");
    let asked = of(&tree, || {
        screen.act(&tree, Does::CloseOutside, Instant::now)
    });
    assert_eq!(asked, [("close_outside", FIRST)], "from the row's menu");

    let tree = two(&["a.txt"], &["a.txt"]);
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Drive(SECOND));
    let now = Instant::now();
    let asked = of(&tree, || {
        screen.click(&tree, "a.txt", || now);
        screen.click(&tree, "a.txt", || now);
    });
    assert_eq!(asked, [("open_outside", SECOND)], "a double click");
}

#[test]
fn trash_lists_every_drive_newest_first() {
    let tree = two(&[], &[]);
    for (at, path) in [(10, "old.txt"), (30, "new.txt")] {
        keep_at(&tree, path, at);
        keep_at(&tree.others[0], &format!("scratch {path}"), at + 5);
    }
    let mut screen = started(&tree);
    let asked = of(&tree, || screen.go(&tree, &Go::Deleted));
    assert_eq!(asked, [("deleted", FIRST), ("deleted", SECOND)]);
    assert_eq!(
        trash(&screen),
        [
            (2, "scratch new.txt"),
            (1, "new.txt"),
            (2, "scratch old.txt"),
            (1, "old.txt")
        ]
    );

    // One that cannot be read leaves the other's, and says so under them.
    let why = "What was deleted could not be read.";
    tree.others[0]
        .unlisted
        .set(Some("the host could not do this"));
    screen.look(&tree, false);
    assert_eq!(trash(&screen).len(), 4, "the rows stay");
    assert_eq!(screen.deleted.as_ref().unwrap().end(), End::Trouble(why));
    screen.go(&tree, &Go::Deleted);
    assert_eq!(trash(&screen), [(1, "new.txt"), (1, "old.txt")]);
    assert_eq!(screen.deleted.as_ref().unwrap().end(), End::Trouble(why));
    // One that may not be seen is left out.
    tree.others[0].partial.set(true);
    screen.look(&tree, false);
    assert_eq!(screen.deleted.as_ref().unwrap().end(), End::All);
    assert_eq!(names_in(&screen).last().unwrap(), words::DELETED);
}

#[test]
fn trash_pages_each_drive_by_its_own_last_id() {
    let tree = two(&[], &[]);
    // The first drive's are all newer, but for its last hundred, which are among the second's.
    let all: u64 = 1500;
    for n in 0..all {
        keep_at(
            &tree,
            &format!("{n:05}"),
            if n < 100 { 2 * n } else { 5000 + n },
        );
        keep_at(&tree.others[0], &format!("{n:05}"), 2 * n + 1);
    }
    let mut screen = started(&tree);
    let asked = of(&tree, || screen.go(&tree, &Go::Deleted));
    assert_eq!(
        asked,
        [("deleted", FIRST), ("deleted", SECOND)],
        "a page each"
    );
    let mut drawn = trash(&screen).len();
    assert_eq!(drawn, STEP);
    while screen.deleted.as_ref().unwrap().end() == End::More {
        screen.more(&tree);
        assert!(trash(&screen).len() <= drawn + STEP);
        drawn = trash(&screen).len();
    }
    let rows = screen.deleted.as_ref().unwrap().rows();
    assert_eq!(rows.len() as u64, 2 * all, "none is skipped or repeated");
    assert!(rows.is_sorted_by(|a, b| a.deleted >= b.deleted));
}

/// A file of one path was deleted in each drive, under one id, and the row of the second's is
/// selected.
fn one_id_in_two() -> (Tree, Screen) {
    let tree = two(&[], &[]);
    tree.keep("a.txt");
    tree.others[0].keep("a.txt");
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Deleted);
    screen.press(&tree, &SECOND.row("id0"));
    (tree, screen)
}

#[test]
fn put_back_goes_to_the_drive_it_was_deleted_from() {
    let (tree, mut screen) = one_id_in_two();
    let act = |screen: &mut Screen, does| of(&tree, || screen.act(&tree, does, Instant::now));
    assert_eq!(act(&mut screen, Does::PutBack), [("put_back", SECOND)]);
    assert_eq!(trash(&screen), [(1, "a.txt")]);
    assert_eq!(*tree.others[0].paths.borrow(), ["a.txt"]);
    assert!(tree.paths.borrow().is_empty());

    // Where the place is taken it is that drive's list that says so, and its name is asked with.
    tree.others[0].keep("b.txt");
    tree.others[0].paths.borrow_mut().push("b.txt".to_owned());
    screen.go(&tree, &Go::Deleted);
    press(screen.deleted.as_mut().unwrap(), "b.txt");
    let asked = [("put_back", SECOND), ("deleted", SECOND)];
    assert_eq!(act(&mut screen, Does::PutBack), asked);
    let asks = "“b.txt” can’t go back to “Scratch”: something else is there now.";
    assert_eq!(screen.question().unwrap().asks, asks);
}

#[test]
fn two_deleted_files_with_one_id_in_two_drives_are_two_rows() {
    let (tree, mut screen) = one_id_in_two();
    let rows = screen.deleted.as_ref().unwrap().rows();
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].row(), rows[1].row());
    let picked = |screen: &Screen| {
        let deleted = screen.deleted.as_ref().unwrap();
        deleted.picked().map(|(file, _)| file.dir)
    };
    assert_eq!(picked(&screen), Some(SECOND));
    screen.menu(&FIRST.row("id0"), 0.0);
    assert_eq!(screen.menu_of(&SECOND.row("id0")), None);
    assert_eq!(picked(&screen), Some(FIRST));
    let asked = of(&tree, || say_yes(&tree, &mut screen, Does::Ask));
    assert_eq!(asked, [("delete_now", FIRST)]);
    assert_eq!(trash(&screen), [(2, "a.txt")]);
}

#[test]
fn a_row_in_trash_names_its_drive_only_when_there_are_two() {
    let (tree, mut screen) = one_id_in_two();
    let named = |screen: &Screen| {
        let rows = screen.deleted.as_ref().unwrap().rows().iter();
        rows.map(|file| screen.name_among(file.dir))
            .collect::<Vec<_>>()
    };
    let both = [Some(HOME.to_owned()), Some(SCRATCH.to_owned())];
    assert_eq!(named(&screen), both);
    tree.drives.borrow_mut().pop();
    assert!(screen.told_drives(&tree));
    assert_eq!(named(&screen), [None]);
}

#[test]
fn drives_changed_adds_a_row_and_keeps_the_open_drive_open() {
    let tree = two(&["Notes/", A], &[]);
    let made = tree.drives.borrow_mut().pop().unwrap();
    let mut screen = started(&tree);
    screen.press(&tree, "Notes");
    screen.press(&tree, A);
    assert_eq!(names_in(&screen), [HOME, words::DELETED]);
    assert_eq!(
        calls(&tree, || _ = screen.told_drives(&tree)),
        ["available_drives", "drives"]
    );
    assert!(!screen.told_drives(&tree), "nothing had changed");

    // Also where it comes before the open one.
    tree.drives.borrow_mut().insert(0, made);
    let made = calls(&tree, || assert!(screen.told_drives(&tree)));
    assert_eq!(
        made,
        ["available_drives", "drives", "deleted"],
        "the open folder is not listed"
    );
    assert_eq!(names_in(&screen), [SCRATCH, HOME, words::DELETED]);
    let open = (screen.window.dir(), screen.window.folder());
    assert_eq!(open, (FIRST, "Notes"));
    assert_eq!(screen.window.chosen().unwrap().0.path, A);
}

fn photos() -> Waiting {
    Waiting {
        drive: 7,
        name: "Photos".to_owned(),
        keeper: Some("Harbour".to_owned()),
    }
}

#[test]
fn a_drive_that_waits_is_asked_for_by_its_number_and_nothing_else_happens() {
    let tree = two(&["Notes/", A], &[]);
    tree.waiting.borrow_mut().push(photos());
    let mut screen = started(&tree);
    assert!(screen.waiting().is_empty(), "the first look asks for none");
    assert!(screen.read_waiting(&tree) && !screen.read_waiting(&tree));
    assert_eq!(screen.waiting(), [photos()]);
    let rows = names_in(&screen);
    assert_eq!(rows, [HOME, SCRATCH, words::DELETED], "it is not a drive");

    screen.press(&tree, "Notes");
    for unasked in [None, Some("permission denied: no click")] {
        tree.unasked.set(unasked);
        let add = Does::AddDrive(7);
        let made = calls(&tree, || screen.act(&tree, add, Instant::now));
        assert_eq!(made, ["ask_add_drive"]);
        assert!(screen.foot().lines.is_empty() && screen.question().is_none());
        assert_eq!(open_in(&screen), (FIRST, "Notes"));
        assert_eq!(screen.waiting(), [photos()], "it waits until Kotton says");
    }
    assert_eq!(*tree.added.borrow(), [7, 7]);
}

#[test]
fn a_drive_that_was_added_is_a_row_as_any_other_and_ejected_waits_again() {
    let tree = two(&["Notes/", A], &[]);
    let added = tree.drives.borrow_mut().pop().unwrap();
    tree.waiting.borrow_mut().push(photos());
    let mut screen = started(&tree);
    // Kotton's word is also of a change to these alone.
    assert!(screen.told_drives(&tree) && !screen.told_drives(&tree));
    screen.act(&tree, Does::AddDrive(7), Instant::now);

    tree.waiting.take();
    tree.drives.borrow_mut().push(added);
    assert!(screen.told_drives(&tree));
    assert!(screen.waiting().is_empty());
    assert_eq!(names_in(&screen), [HOME, SCRATCH, words::DELETED]);
    assert_eq!(
        open_in(&screen),
        (FIRST, ""),
        "the window stays where it was"
    );

    tree.drives.borrow_mut().pop();
    tree.waiting.borrow_mut().push(photos());
    assert!(screen.told_drives(&tree));
    assert_eq!(names_in(&screen), [HOME, words::DELETED]);
    assert_eq!(screen.waiting(), [photos()]);
}

/// Two drives of which the second is not made yet, with a file of the first selected, once New drive
/// is pressed. The drive is given with them.
fn new_drive_pressed() -> (Tree, Screen, Drive) {
    let tree = two(&["Notes/", A], &["b.txt"]);
    let made = tree.drives.borrow_mut().pop().unwrap();
    let mut screen = started(&tree);
    screen.press(&tree, "Notes");
    screen.press(&tree, A);
    let asked = calls(&tree, || screen.act(&tree, Does::NewDrive, Instant::now));
    assert_eq!(asked, ["ask_new_drive"], "and nothing is read for it");
    assert_eq!(
        names_in(&screen),
        [HOME, words::DELETED],
        "none is made yet"
    );
    assert!(screen.foot().lines.is_empty() && screen.question().is_none());
    (tree, screen, made)
}

fn open_in(screen: &Screen) -> (Dir, &str) {
    (screen.window.dir(), screen.window.folder())
}

#[test]
fn the_drive_just_made_is_opened() {
    let (tree, mut screen, made) = new_drive_pressed();
    tree.drives.borrow_mut().push(made);
    let read = calls(&tree, || assert!(screen.told_drives(&tree)));
    assert_eq!(read, ["available_drives", "drives", "list", "deleted"]);
    assert_eq!(names_in(&screen), [HOME, SCRATCH, words::DELETED]);
    assert_eq!(open_in(&screen), (SECOND, ""));
    assert_eq!(names(&screen.window), ["b.txt"]);

    // From Trash too, and where it is the first of all.
    let (tree, mut screen, made) = new_drive_pressed();
    screen.go(&tree, &Go::Deleted);
    screen.act(&tree, Does::NewDrive, Instant::now);
    tree.drives.borrow_mut().push(made);
    screen.told_drives(&tree);
    assert!(screen.deleted.is_none());
    assert_eq!(open_in(&screen), (SECOND, ""));

    let tree = two(&["a.txt"], &[]);
    let made = tree.drives.take();
    let mut screen = started(&tree);
    screen.act(&tree, Does::NewDrive, Instant::now);
    tree.drives.borrow_mut().push(made[0].clone());
    let read = calls(&tree, || assert!(screen.told_drives(&tree)));
    assert_eq!(
        read,
        ["available_drives", "drives", "list", "deleted"],
        "and is listed once"
    );
    assert_eq!(names(&screen.window), ["a.txt"]);
}

#[test]
fn a_drive_made_later_moves_nothing() {
    let stays = |tree: &Tree, screen: &mut Screen, made: Vec<Drive>| {
        let was = screen.window.folder().to_owned();
        tree.drives.borrow_mut().extend(made);
        assert!(screen.told_drives(tree));
        assert_eq!(open_in(screen), (FIRST, was.as_str()));
    };
    // The card is gone once anything in the window is pressed, also where nothing is.
    let (tree, mut screen, made) = new_drive_pressed();
    screen.pointed();
    stays(&tree, &mut screen, vec![made]);
    assert_eq!(screen.window.chosen().unwrap().0.path, A);
    let (tree, mut screen, made) = new_drive_pressed();
    screen.go(&tree, &Go::Folder(String::new()));
    stays(&tree, &mut screen, vec![made]);

    // An ask that was not taken shows no card.
    let (tree, mut screen, made) = new_drive_pressed();
    tree.unasked
        .set(Some("this call has asked for a drive's card already"));
    screen.act(&tree, Does::NewDrive, Instant::now);
    stays(&tree, &mut screen, vec![made]);

    // The next change ends it, and of two that are new neither is known to be the one.
    let (tree, mut screen, made) = new_drive_pressed();
    tree.drives.borrow_mut()[0].facts = here("House");
    stays(&tree, &mut screen, Vec::new());
    stays(&tree, &mut screen, vec![made]);
    let (tree, mut screen, made) = new_drive_pressed();
    let other = drive(Dir(3), here("Attic"));
    stays(&tree, &mut screen, vec![made, other]);
}

#[test]
fn drive_settings_is_offered_for_a_drive_this_computer_keeps() {
    let tree = two(&["Notes/"], &["Notes/"]);
    let mut screen = started(&tree);
    assert!(screen.has_settings());
    // It is asked of the open drive, from any folder of it.
    screen.go(&tree, &Go::Drive(SECOND));
    screen.press(&tree, "Notes");
    assert!(screen.has_settings());
    let asked = of(&tree, || {
        screen.act(&tree, Does::DriveSettings, Instant::now)
    });
    assert_eq!(asked, [("ask_drive_settings", SECOND)]);
    assert!(screen.foot().lines.is_empty());
}

#[test]
fn drive_settings_is_offered_for_a_drive_a_host_keeps() {
    let tree = two(&["a.txt"], &[]);
    let mut screen = started(&tree);
    for kept_by in [KeeperKind::OwnComputer, KeeperKind::Host] {
        tree.drives.borrow_mut()[0].facts = Some(facts(kept_by, Some("Attic")));
        screen.look(&tree, false);
        assert!(screen.has_settings());
        let settings = Does::DriveSettings;
        let asked = calls(&tree, || screen.act(&tree, settings, Instant::now));
        assert_eq!(asked, ["ask_drive_settings"]);
        assert!(screen.foot().lines.is_empty() && screen.question().is_none());
    }

    // Ejected on Kotton's card, it is no longer among the drives, and waits.
    tree.drives.borrow_mut().remove(0);
    tree.waiting.borrow_mut().push(photos());
    assert!(screen.told_drives(&tree));
    assert_eq!(names_in(&screen), [SCRATCH, words::DELETED]);
    assert_eq!(open_in(&screen), (SECOND, ""));
    assert_eq!(screen.waiting(), [photos()]);
}

#[test]
fn a_drive_kotton_cannot_describe_and_trash_offer_no_settings() {
    let tree = two(&["a.txt"], &[]);
    let mut screen = started(&tree);
    let none = |screen: &mut Screen| {
        assert!(!screen.has_settings());
        let act = |s: &mut Screen| s.act(&tree, Does::DriveSettings, Instant::now);
        assert!(calls(&tree, || act(screen)).is_empty());
    };
    // Nor has Trash any over a drive that has them.
    tree.drives.borrow_mut()[0].facts = None;
    screen.look(&tree, false);
    none(&mut screen);
    screen.go(&tree, &Go::Drive(SECOND));
    assert!(screen.has_settings());
    screen.go(&tree, &Go::Deleted);
    none(&mut screen);
}

#[test]
fn an_ask_for_a_card_that_is_not_taken_is_said_until_the_next_click() {
    let tree = two(&["a.txt"], &[]);
    let mut screen = started(&tree);
    let (may_not, failed) = (
        "permission denied: it holds no whole drive",
        "this call has asked for a drive's card already",
    );
    for (does, answer, why) in [
        (Does::NewDrive, failed, "No drive could be made."),
        (
            Does::DriveSettings,
            may_not,
            "Files is not allowed to change this drive.",
        ),
        (
            Does::DriveSettings,
            failed,
            "The drive’s settings could not be opened.",
        ),
    ] {
        tree.unasked.set(Some(answer));
        screen.act(&tree, does, Instant::now);
        let foot = screen.foot();
        let [(line, false)] = &foot.lines[..] else {
            panic!("{foot:?}");
        };
        assert_eq!((line.more.as_str(), line.problem), (why, true));
        screen.press(&tree, "a.txt");
        assert!(screen.foot().lines.is_empty());
    }
    // How a copy goes stays said beside it.
    stands(&tree, &mut screen, BringingIn, TransferState::Running(2));
    screen.act(&tree, Does::NewDrive, Instant::now);
    assert_eq!(screen.foot().lines.len(), 2);
}

#[test]
fn a_renamed_drive_stays_open_under_its_new_name() {
    let tree = two(&[], &["Notes/"]);
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Drive(SECOND));
    screen.press(&tree, "Notes");
    tree.drives.borrow_mut()[1].facts = here("Desk");
    assert!(screen.told_drives(&tree));
    assert_eq!(sidebar(&screen)[1], row("Desk", true));
    let path: Vec<_> = screen.path().into_iter().map(|(name, _)| name).collect();
    assert_eq!(path, ["Desk", "Notes"]);
}

#[test]
fn a_drive_held_is_found_again_by_what_it_is_called_now_and_its_keeper() {
    let here = super::here;
    let away = |name: &str| {
        let attic = facts(KeeperKind::OwnComputer, Some("Attic"));
        Some(Facts {
            name: name.to_owned(),
            ..attic
        })
    };
    let held = [here("Home"), away("Desk"), here("Desk")];
    let read = [here("Desk"), here("New"), away("Desk"), here("Home")];
    assert_eq!(same(&held, &read), [Some(2), None, Some(1), Some(0)]);
    // No directory is taken for two.
    let twice = [here("Home"), here("Home")];
    assert_eq!(same(&held, &twice), [Some(0), None]);
    // Those that nothing is told of are the same while there are as many.
    let held = [None, here("Home"), None];
    let read = [None, here("Home"), None];
    assert_eq!(same(&held, &read), [Some(0), Some(1), Some(2)]);
    assert_eq!(same(&held, &read[..2]), [None, Some(1)]);
}

#[test]
fn the_open_drive_gone_shows_the_first() {
    let tree = two(&["a.txt"], &["Notes/", "a.txt"]);
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Drive(SECOND));
    menu(&mut screen, "a.txt");
    tree.drives.borrow_mut().pop();
    let made = of(&tree, || assert!(screen.told_drives(&tree)));
    assert_eq!(made, [("list", FIRST), ("deleted", FIRST)]);
    assert_eq!(sidebar(&screen)[0], row(HOME, true));
    assert_eq!(names(&screen.window), ["a.txt"]);
    assert_eq!(screen.up(), None, "not a menu of the other drive's row");
    assert_eq!(screen.window.chosen(), None);

    // Where Trash is on show it stays, and the drive behind it is the first.
    let tree = two(&["a.txt"], &[]);
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Drive(SECOND));
    screen.go(&tree, &Go::Deleted);
    tree.drives.borrow_mut().pop();
    assert!(screen.look(&tree, false));
    assert!(screen.deleted.is_some());
    assert_eq!(screen.window.dir(), FIRST);
}

#[test]
fn trash_on_show_is_empty_once_every_drive_is_gone() {
    let (tree, mut screen) = one_id_in_two();
    tree.drives.borrow_mut().clear();
    assert!(screen.look(&tree, false));
    let body = screen.deleted.as_ref().map(Deleted::body);
    assert_eq!(body, Some(Body::Empty));
}

#[test]
fn a_file_open_outside_in_a_drive_that_is_gone_is_no_longer_told_of() {
    let (tree, mut screen) = open_in_two();
    screen.go(&tree, &Go::Drive(SECOND));
    screen.press(&tree, "a.txt");
    say_yes(&tree, &mut screen, Does::Ask);
    tree.drives.borrow_mut().pop();
    screen.told_drives(&tree);
    let line = |line: &words::Line| (line.says.clone(), line.more.clone());
    let told: Vec<_> = screen.told_of_outside().iter().map(line).collect();
    assert_eq!(told, [("a.txt".to_owned(), NOT_ENDED.to_owned())]);
    assert_eq!(screen.foot().open.len(), 0, "one is open, and is a line");
    assert_eq!(screen.foot().lines.len(), 2);
    assert!(tree.kept.borrow().is_empty() && tree.others[0].kept.borrow().is_empty());
}

#[test]
fn no_drive_says_so_and_offers_trash_alone() {
    let tree = tree(&["a.txt"]);
    let home = tree.drives.borrow_mut().pop().unwrap();
    let mut screen = started(&tree);
    assert!(screen.has_nothing());
    assert_eq!(names_in(&screen), [words::DELETED]);
    assert_eq!(words::NO_DRIVES, "No drives yet.");
    assert!(!screen.imports());
    screen.act(&tree, Does::Import, Instant::now);
    screen.look(&tree, false);
    assert!(tree.of.borrow().is_empty(), "there is none to ask");
    screen.go(&tree, &Go::Deleted);
    let body = screen.deleted.as_ref().map(Deleted::body);
    assert_eq!((body, screen.has_nothing()), (Some(Body::Empty), false));

    // The first one made is shown.
    let mut screen = started(&tree);
    tree.drives.borrow_mut().push(home);
    assert!(screen.told_drives(&tree));
    assert_eq!(names(&screen.window), ["a.txt"]);
}

#[test]
fn the_window_brought_to_the_front_asks_what_each_drive_is_again() {
    let tree = two(&["a.txt"], &[]);
    let mut screen = started(&tree);
    let says = |screen: &Screen| screen.sidebar()[0].says.clone().unwrap();
    assert_eq!(says(&screen), "Only on this computer");
    // Kotton has not told Files of this.
    tree.drives.borrow_mut()[0].facts = Some(facts(KeeperKind::OwnComputer, Some("Attic")));
    tree.of.take();
    let made = calls(&tree, || assert!(screen.look_again(&tree)));
    let asked = [
        "available_drives",
        "drives",
        "transfer",
        "outside",
        "outside",
        "deleted",
        "list",
    ];
    assert_eq!(made, asked);
    assert_eq!(says(&screen), "Hosted by Attic");
}

#[test]
fn no_word_drawn_is_one_that_files_does_not_use() {
    for source in [
        include_str!("../words.rs"),
        include_str!("../view.rs"),
        include_str!("../choices.rs"),
        include_str!("../screen.rs"),
        include_str!("../../manifest.toml"),
    ] {
        let is_code = |line: &&str| !line.trim_start().starts_with(['/', '#']);
        for line in source.lines().filter(is_code) {
            let line = line.to_lowercase();
            for word in [
                "vault", "storage", "mailbox", "kept by", "backup", "safe", "synced", "cloud",
            ] {
                assert!(!line.contains(word), "{line}");
            }
        }
    }
}

#[test]
fn the_manifest_asks_for_all_drives() {
    let manifest = include_str!("../../manifest.toml");
    let (_, asks) = manifest.split_once("[[capabilities]]").unwrap();
    let asks: Vec<String> = asks
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    assert_eq!(
        asks,
        [
            r#"id = "drives""#,
            r#"type = "vfs-tree""#,
            r#"access = ["read", "write"]"#,
            r#"default = "/""#,
            r#"drives = "all""#,
            r#"label = "Drive""#,
        ]
    );
}
