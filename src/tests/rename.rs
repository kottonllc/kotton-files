// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Rename… does to a row.

use super::*;
use crate::rename::Renaming;

const TAKEN: &str = "already exists";
/// As Kotton answers them.
const NOT_ONE: &str =
    "permission denied: a file or a folder is called one name in the folder it is in";
const LONG: &str = "permission denied: a path here would be longer than one may be";
const OPEN: &str = "permission denied: this is open in another program, or holds a file that is";

/// Choose Rename… in the menu of a row.
fn begin(tree: &Tree, screen: &mut Screen, row: &str) {
    screen.menu(row, 0.0);
    screen.act(tree, Does::Rename, Instant::now);
}

/// The row that is being renamed, the name its field starts with, and why it was refused.
fn field(screen: &Screen) -> Option<(&str, &str, Option<&str>)> {
    let renaming = screen.renaming()?;
    let path = renaming.at.path.as_str();
    Some((path, renaming.was(), renaming.refused()))
}

/// Type a name in the field, and press Enter `at` so long after.
fn enter(tree: &Tree, screen: &mut Screen, name: &str, at: Instant) -> Vec<&'static str> {
    screen.typed(name.to_owned());
    calls(tree, || screen.rename(tree, || at))
}

fn selected(screen: &Screen) -> Option<(&str, Chosen)> {
    let (entry, stands) = screen.window.chosen()?;
    Some((entry.path.as_str(), stands))
}

#[test]
fn rename_is_offered_for_what_can_be_renamed() {
    let (tree, mut screen) = notes();
    let first = |screen: &mut Screen, row: &str| menu(screen, row).0[0] == "Rename…";
    let is_offered = |screen: &mut Screen, row: &str| menu(screen, row).0.contains(&"Rename…");
    let top = Go::Folder(String::new());
    assert!(first(&mut screen, A));
    // Files that are being copied do not stand in its way.
    stands(&tree, &mut screen, BringingIn, TransferState::Running(2));
    assert!(first(&mut screen, A));
    screen.go(&tree, &top);
    assert!(first(&mut screen, "Notes"));

    // Neither what is open in another program, or asked about, nor the folder it is in.
    for (state, is_free) in [
        (OutsideState::Asking, false),
        (OutsideState::Open, false),
        (OutsideState::Saving, false),
        (OutsideState::Closed, true),
    ] {
        stand_outside(&tree, &mut screen, &[(A, state, None)]);
        screen.go(&tree, &Go::Folder("Notes".to_owned()));
        assert_eq!(is_offered(&mut screen, A), is_free, "{state:?}");
        begin(&tree, &mut screen, A);
        assert_eq!(field(&screen).is_some(), is_free, "{state:?}");
        screen.go(&tree, &top);
        assert_eq!(is_offered(&mut screen, "Notes"), is_free, "{state:?}");
    }

    tree.drives.borrow_mut()[0].writes = false;
    screen.look(&tree, false);
    assert!(!is_offered(&mut screen, "Notes"), "a drive only read");
    begin(&tree, &mut screen, "Notes");
    assert_eq!(field(&screen), None);

    tree.drives.borrow_mut()[0].writes = true;
    tree.keep(A);
    screen.look(&tree, false);
    screen.go(&tree, &Go::Deleted);
    assert!(!is_offered(&mut screen, ID0), "nor in Trash");
    screen.act(&tree, Does::Rename, Instant::now);
    assert_eq!(field(&screen), None);
}

#[test]
fn the_row_becomes_a_field_holding_the_whole_name() {
    let (tree, mut screen) = notes();
    let asked = calls(&tree, || begin(&tree, &mut screen, A));
    assert!(asked.is_empty(), "{asked:?}");
    assert_eq!(field(&screen), Some((A, "a.txt", None)));
    assert_eq!((screen.up(), screen.question()), (None, None));
    // The keys are the field's, so none goes round the window's own stops.
    assert!(!screen.tab(false) && !screen.tab(true) && screen.stop().is_none());
    screen.typed("b".to_owned());
    assert_eq!(
        field(&screen),
        Some((A, "a.txt", None)),
        "it is not typed over"
    );
}

#[test]
fn enter_renames_and_selects_the_row() {
    let tree = tree(&["a.txt", "Notes/", "Notes/a.txt", "Notes/In/", "Zoo/"]);
    let mut screen = started(&tree);
    let now = Instant::now();
    begin(&tree, &mut screen, "Notes");
    let asked = enter(&tree, &mut screen, "Trips", now);
    assert_eq!(asked, ["rename", "list"]);
    assert_eq!(names(&screen.window), ["Trips", "Zoo", "a.txt"]);
    assert_eq!(selected(&screen), Some(("Trips", Chosen::Quiet)));
    assert_eq!((field(&screen), screen.foot().lines.len()), (None, 0));
    // A second Enter has nothing to rename.
    assert!(calls(&tree, || screen.rename(&tree, || now)).is_empty());

    // In a folder it stays there, and what was in the one renamed is still in it.
    screen.click(&tree, "Trips", || now);
    begin(&tree, &mut screen, "Trips/a.txt");
    enter(&tree, &mut screen, "z.txt", now);
    assert_eq!(names(&screen.window), ["In", "z.txt"]);
    assert_eq!(selected(&screen), Some(("Trips/z.txt", Chosen::Quiet)));
}

#[test]
fn a_renamed_row_is_drawn_wherever_it_falls_in_a_long_folder() {
    let all: Vec<String> = (0..3000).map(|i| format!("A{i:05}")).collect();
    let tree = tree(&all.iter().map(String::as_str).collect::<Vec<_>>());
    let mut screen = started(&tree);
    begin(&tree, &mut screen, "A00001");
    enter(&tree, &mut screen, "Z", Instant::now());
    assert_eq!(selected(&screen), Some(("Z", Chosen::Quiet)));
    assert_eq!(names(&screen.window).last(), Some(&"Z"));
    assert!(!names(&screen.window).contains(&"A00001"));
}

#[test]
fn a_row_has_its_new_name_where_the_folder_cannot_be_read_again() {
    let (tree, mut screen) = notes();
    begin(&tree, &mut screen, A);
    tree.unread.set(true);
    enter(&tree, &mut screen, "b.txt", Instant::now());
    assert_eq!(names(&screen.window), ["b.txt"]);
    assert_eq!(selected(&screen), Some((B, Chosen::Quiet)));
    assert!(matches!(screen.window.end(), End::Trouble(_)));
}

/// What leaves a row as it was, asking nothing of Kotton.
fn puts_back(does: impl Fn(&mut Screen) -> bool) {
    let tree = tree(&["a.txt", "Notes/"]);
    let mut screen = started(&tree);
    for row in ["Notes", "a.txt"] {
        begin(&tree, &mut screen, row);
        screen.typed("other".to_owned());
        let asked = calls(&tree, || assert!(does(&mut screen), "it is drawn again"));
        assert!(asked.is_empty(), "{asked:?}");
        assert_eq!(field(&screen), None);
        assert_eq!(names(&screen.window), ["Notes", "a.txt"]);
        assert!(!does(&mut screen), "there is nothing more to leave");
    }
}

#[test]
fn escape_puts_the_row_back() {
    puts_back(Screen::escape);
}

#[test]
fn a_click_elsewhere_puts_the_row_back() {
    puts_back(Screen::leave_name);
}

#[test]
fn a_name_left_as_it_was_changes_nothing() {
    let (tree, mut screen) = notes();
    let now = Instant::now();
    begin(&tree, &mut screen, A);
    let asked = calls(&tree, || screen.rename(&tree, || now));
    assert!(asked.is_empty() && field(&screen).is_none());
    for name in ["", "a.txt"] {
        begin(&tree, &mut screen, A);
        screen.typed("b".to_owned());
        assert!(enter(&tree, &mut screen, name, now).is_empty());
        assert_eq!(field(&screen), None);
    }
    assert_eq!(selected(&screen), Some((A, Chosen::Quiet)));
}

#[test]
fn a_name_of_only_spaces_asks_nothing() {
    let (tree, mut screen) = notes();
    let now = Instant::now();
    begin(&tree, &mut screen, A);
    assert!(enter(&tree, &mut screen, "   ", now).is_empty());
    assert_eq!(field(&screen), None);
    assert_eq!(selected(&screen), Some((A, Chosen::Quiet)));
}

#[test]
fn a_refusal_goes_when_the_name_is_typed_again() {
    let could_not = "The name could not be changed.";
    for (answer, says, reads) in [
        (TAKEN, "“notes” is already here.", false),
        (NOT_ONE, "That name can't be used.", false),
        (LONG, "That name is too long.", false),
        (OPEN, could_not, true),
        ("not found", could_not, true),
        ("the host could not do this", could_not, true),
    ] {
        let (tree, mut screen) = notes();
        let now = Instant::now();
        begin(&tree, &mut screen, A);
        tree.unnamed.set(Some(answer));
        let asked = enter(&tree, &mut screen, "notes", now);
        assert_eq!(asked[0], "rename");
        assert_eq!(asked.contains(&"list"), reads, "{answer}");
        assert_eq!(field(&screen), Some((A, "a.txt", Some(says))));
        assert!(screen.foot().lines.is_empty(), "it is said once");

        // Another Enter at once asks nothing, and later asks again.
        let soon = now + TWICE - Duration::from_millis(1);
        assert!(calls(&tree, || screen.rename(&tree, || soon)).is_empty());
        let again = calls(&tree, || screen.rename(&tree, || now + TWICE));
        assert_eq!(again[0], "rename");

        assert!(!screen.typed("notes".to_owned()), "it is the same name");
        assert_eq!(field(&screen).unwrap().2, Some(says));
        assert!(screen.typed("notes2".to_owned()));
        assert_eq!(field(&screen), Some((A, "a.txt", None)));
        tree.unnamed.set(None);
        enter(&tree, &mut screen, "notes2", now + TWICE);
        assert_eq!(names(&screen.window), ["notes2"]);
    }
}

#[test]
fn a_folders_name_is_taken_for_a_file_too() {
    let tree = tree(&["a.txt", "Notes/", "Notes/b.txt"]);
    let mut screen = started(&tree);
    begin(&tree, &mut screen, "a.txt");
    enter(&tree, &mut screen, "Notes", Instant::now());
    let says = Some("“Notes” is already here.");
    assert_eq!(field(&screen), Some(("a.txt", "a.txt", says)));
}

#[test]
fn one_row_is_renamed_at_a_time_and_anything_else_ends_it() {
    type Ends = fn(&Tree, &mut Screen);
    let ends: [(&str, Ends); 6] = [
        ("another menu", |_, screen| screen.menu("b.txt", 0.0)),
        ("a folder", |tree, screen| {
            screen.go(tree, &Go::Folder("Notes".to_owned()));
        }),
        ("a drive", |tree, screen| screen.go(tree, &Go::Drive(FIRST))),
        ("Trash", |tree, screen| screen.go(tree, &Go::Deleted)),
        ("a row that is gone", |tree, screen| {
            tree.paths.borrow_mut().retain(|path| path != "a.txt");
            screen.look(tree, false);
        }),
        ("a drive that is gone", |tree, screen| {
            tree.drives.borrow_mut().clear();
            screen.told_drives(tree);
        }),
    ];
    for (what, ends) in ends {
        let tree = tree(&["a.txt", "b.txt", "Notes/"]);
        let mut screen = started(&tree);
        begin(&tree, &mut screen, "b.txt");
        begin(&tree, &mut screen, "a.txt");
        assert_eq!(screen.renaming().map(Renaming::was), Some("a.txt"));
        // A row beside it that comes or goes does not end it.
        tree.paths.borrow_mut().push("c.txt".to_owned());
        screen.look(&tree, false);
        assert!(field(&screen).is_some());
        screen.typed("other".to_owned());
        tree.calls.take();
        ends(&tree, &mut screen);
        assert_eq!(field(&screen), None, "{what}");
        screen.rename(&tree, Instant::now);
        assert!(!tree.calls.borrow().contains(&"rename"), "{what}");
    }
}
