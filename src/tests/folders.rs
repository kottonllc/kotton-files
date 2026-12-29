// SPDX-License-Identifier: AGPL-3.0-or-later
//! What New folder makes.

use super::*;

/// Press New folder, `at` so many times [`TWICE`] after the start.
fn make(tree: &Tree, screen: &mut Screen, start: Instant, at: u32) {
    screen.act(tree, Does::NewFolder, || start + TWICE * at);
}

fn selected(screen: &Screen) -> Option<(&str, Chosen)> {
    let (entry, stands) = screen.window.chosen()?;
    Some((entry.path.as_str(), stands))
}

#[test]
fn new_folder_is_offered_where_the_folder_can_be_written() {
    let (tree, mut screen) = notes();
    let start = Instant::now();
    assert!(screen.makes_folders());
    screen.go(&tree, &Go::Folder(String::new()));
    assert!(screen.makes_folders(), "at the top too");
    // Files that are being copied do not stand in its way.
    stands(&tree, &mut screen, BringingIn, TransferState::Running(2));
    assert!(screen.makes_folders() && !screen.imports());

    screen.go(&tree, &Go::Deleted);
    assert!(!screen.makes_folders(), "not in Trash");
    make(&tree, &mut screen, start, 0);
    tree.drives.borrow_mut()[0].writes = false;
    screen.go(&tree, &Go::Folder(String::new()));
    screen.look(&tree, false);
    assert!(!screen.makes_folders());
    make(&tree, &mut screen, start, 1);
    tree.drives.borrow_mut().clear();
    screen.look(&tree, false);
    assert!(!screen.makes_folders(), "nor with no drive");
    assert!(!tree.calls.borrow().contains(&"make_folder"));
}

#[test]
fn a_press_makes_new_folder_and_selects_it() {
    let (tree, mut screen) = notes();
    let start = Instant::now();
    let made = calls(&tree, || make(&tree, &mut screen, start, 0));
    assert_eq!(made, ["make_folder", "list"]);
    assert_eq!(names(&screen.window), ["New folder", "a.txt"]);
    let new = Some(("Notes/New folder", Chosen::Quiet));
    assert_eq!(selected(&screen), new);
    assert!(screen.foot().lines.is_empty() && screen.question().is_none());

    // It stays selected while it is there, as a file does, and a click opens it.
    screen.show_open();
    screen.close();
    tree.paths.borrow_mut().push("Notes/b.txt".to_owned());
    screen.look(&tree, false);
    assert_eq!(selected(&screen), new);
    screen.click(&tree, "Notes/New folder", || start);
    assert_eq!(screen.window.body(), Body::Empty);

    // One is made in there too, and one at the top.
    make(&tree, &mut screen, start, 1);
    assert_eq!(selected(&screen).unwrap().0, "Notes/New folder/New folder");
    screen.go(&tree, &Go::Drive(FIRST));
    make(&tree, &mut screen, start, 2);
    assert_eq!(selected(&screen).unwrap().0, "New folder");
}

#[test]
fn a_new_folder_is_drawn_wherever_it_falls_in_a_long_one() {
    for (kind, n) in [("/", 300), ("", 3000)] {
        let all: Vec<String> = (0..n).map(|i| format!("A{i:05}{kind}")).collect();
        let tree = tree(&all.iter().map(String::as_str).collect::<Vec<_>>());
        let mut screen = started(&tree);
        make(&tree, &mut screen, Instant::now(), 0);
        assert_eq!(selected(&screen).unwrap().0, "New folder");
        assert!(names(&screen.window).contains(&"New folder"));
        // What is read after it repeats and skips nothing.
        while screen.window.end() == End::More {
            screen.more(&tree);
        }
        let mut drawn = names(&screen.window);
        drawn.sort();
        let all = all.iter().map(|name| name.trim_end_matches('/'));
        assert!(drawn.into_iter().eq(all.chain(["New folder"])));
    }
}

#[test]
fn a_taken_name_makes_new_folder_2() {
    // Whether a folder or a file has it.
    let tree = tree(&["New folder/", "New folder (2)"]);
    let mut screen = started(&tree);
    make(&tree, &mut screen, Instant::now(), 0);
    assert_eq!(selected(&screen).unwrap().0, "New folder (3)");

    let taken = (3..=NAMES).map(|n| format!("New folder ({n})/"));
    tree.paths.borrow_mut().extend(taken);
    let asked = calls(&tree, || make(&tree, &mut screen, Instant::now(), 1));
    assert_eq!(asked, vec!["make_folder"; NAMES as usize]);
    let foot = screen.foot();
    assert_eq!(foot.lines[0].0.more, "The folder could not be made.");
}

#[test]
fn a_folder_that_is_not_made_says_so() {
    for why in ["the host could not do this", "permission denied: read only"] {
        let (tree, mut screen) = notes();
        let start = Instant::now();
        tree.broken.set(Some(why));
        let asked = calls(&tree, || make(&tree, &mut screen, start, 0));
        assert_eq!(asked, ["make_folder"], "it is asked once");
        let foot = screen.foot();
        let [(line, false)] = &foot.lines[..] else {
            panic!("{foot:?}");
        };
        let said = (line.more.as_str(), line.problem);
        assert_eq!(said, ("The folder could not be made.", true));
        assert_eq!(names(&screen.window), ["a.txt"]);
        assert_eq!(selected(&screen), Some((A, Chosen::Quiet)));

        // The second click of a double click leaves the words, and the next elsewhere does not.
        screen.act(&tree, Does::NewFolder, || start);
        assert_eq!(screen.foot(), foot);
        screen.press(&tree, A);
        assert!(screen.foot().lines.is_empty());
    }
}

#[test]
fn a_double_click_makes_one_folder() {
    let (tree, mut screen) = notes();
    let start = Instant::now();
    // The first is slow to be made, which takes none of the time.
    let clock = || {
        let is_made = tree.calls.borrow().contains(&"make_folder");
        start + if is_made { 3 * TWICE } else { Duration::ZERO }
    };
    screen.act(&tree, Does::NewFolder, clock);
    let soon = TWICE - Duration::from_millis(1);
    // A third click as soon after the second makes none either.
    for n in 1..=2 {
        screen.act(&tree, Does::NewFolder, || start + 3 * TWICE + n * soon);
    }
    assert_eq!(names(&screen.window), ["New folder", "a.txt"]);
    make(&tree, &mut screen, start, 6);
    assert_eq!(
        names(&screen.window),
        ["New folder", "New folder (2)", "a.txt"]
    );
}
