// SPDX-License-Identifier: AGPL-3.0-or-later

use std::cell::{Cell, RefCell};

use crate::window::{Body, End, Entry, Store, Strip, Window, PAGE, STEP};
use crate::{style, tokens, words};

/// A tree of paths, which answers as the contract says. A path ending in `/` is a folder.
#[derive(Default)]
struct Tree {
    paths: RefCell<Vec<String>>,
    /// Answered instead, while it is set.
    broken: Cell<Option<&'static str>>,
    /// The `after` of each listing asked for.
    asked: RefCell<Vec<Option<String>>>,
}

fn tree(paths: &[&str]) -> Tree {
    Tree {
        paths: RefCell::new(paths.iter().map(|p| p.to_string()).collect()),
        ..Tree::default()
    }
}

impl Store for Tree {
    fn list(&self, folder: &str, after: Option<&str>) -> Result<Vec<Entry>, String> {
        self.asked.borrow_mut().push(after.map(str::to_owned));
        if let Some(why) = self.broken.get() {
            return Err(why.to_owned());
        }
        let beneath = match folder {
            "" => String::new(),
            folder => format!("{folder}/"),
        };
        let mut found: Vec<Entry> = self
            .paths
            .borrow()
            .iter()
            .filter_map(|path| {
                let rest = path.strip_prefix(&beneath)?;
                let name = rest.strip_suffix('/').unwrap_or(rest);
                (!name.is_empty() && !name.contains('/')).then(|| Entry {
                    path: format!("{beneath}{name}"),
                    is_dir: rest.ends_with('/'),
                    size: 5,
                    modified: None,
                })
            })
            .filter(|e| after.is_none_or(|after| e.path.as_str() > after))
            .collect();
        found.sort_by(|a, b| a.path.cmp(&b.path));
        found.truncate(PAGE);
        Ok(found)
    }

    fn delete(&self, file: &str) -> Result<(), String> {
        if let Some(why) = self.broken.get() {
            return Err(why.to_owned());
        }
        self.paths.borrow_mut().retain(|p| p != file);
        Ok(())
    }
}

fn opened(tree: &Tree, folder: &str) -> Window {
    let mut window = Window::default();
    window.open(tree, folder);
    window
}

fn names(window: &Window) -> Vec<&str> {
    window.rows().iter().map(|e| e.name()).collect()
}

#[test]
fn folders_come_first_and_each_kind_is_by_name() {
    let tree = tree(&["b.txt", "Zoo/", "A.txt", "c.txt", "art/", "art/in.txt"]);
    let window = opened(&tree, "");
    assert_eq!(names(&window), ["art", "Zoo", "A.txt", "b.txt", "c.txt"]);
    assert_eq!(window.body(), Body::Rows);
    assert_eq!(window.end(), End::All);
}

#[test]
fn a_folder_opens_and_each_part_of_the_path_leads_back() {
    let tree = tree(&["Photos/", "Photos/Trip/", "Photos/Trip/sea.jpg"]);
    let mut window = opened(&tree, "");
    window.press(&tree, "Photos");
    window.press(&tree, "Photos/Trip");
    assert_eq!(names(&window), ["sea.jpg"]);
    let path = window.path();
    let path: Vec<_> = path.iter().map(|(n, p)| (n.as_str(), p.as_str())).collect();
    assert_eq!(
        path,
        [
            (words::TOP, ""),
            ("Photos", "Photos"),
            ("Trip", "Photos/Trip")
        ]
    );
    window.open(&tree, "Photos");
    assert_eq!(names(&window), ["Trip"]);
}

#[test]
fn only_a_folder_that_was_read_is_said_to_be_empty() {
    let tree = tree(&[]);
    assert_eq!(opened(&tree, "").body(), Body::Empty);

    tree.broken.set(Some("the host could not do this"));
    let mut window = opened(&tree, "");
    let why = "This folder could not be opened.";
    assert_eq!(window.body(), Body::Trouble(why));

    window.more(&tree);
    assert_eq!(window.body(), Body::Trouble(why));
    tree.broken.set(None);
    window.more(&tree);
    assert_eq!(window.body(), Body::Empty);
}

#[test]
fn ten_thousand_entries_are_read_and_drawn_a_part_at_a_time() {
    let all: Vec<String> = (0..10_000).map(|i| format!("{i:05}.txt")).collect();
    let tree = tree(&all.iter().map(String::as_str).collect::<Vec<_>>());
    let mut window = opened(&tree, "");
    assert_eq!(window.rows().len(), STEP);
    assert_eq!(tree.asked.borrow().len(), 1);

    let mut drawn = STEP;
    while window.end() == End::More {
        let asked = tree.asked.borrow().len();
        window.more(&tree);
        assert!(window.rows().len() <= drawn + STEP);
        assert!(tree.asked.borrow().len() <= asked + 1);
        drawn = window.rows().len();
    }
    assert_eq!(names(&window), all);
    assert_eq!(tree.asked.borrow().len(), 10_000 / PAGE + 1);
}

#[test]
fn a_folder_on_a_later_page_goes_to_the_top_and_no_drawn_row_is_lost() {
    let mut paths: Vec<String> = (0..1500).map(|i| format!("{i:05}.txt")).collect();
    paths.extend((0..300).map(|i| format!("z{i:03}/")));
    let tree = tree(&paths.iter().map(String::as_str).collect::<Vec<_>>());
    let mut window = opened(&tree, "");
    while tree.asked.borrow().len() < 2 {
        window.more(&tree);
    }
    // A thousand files were drawn, and the page read brought every folder.
    assert_eq!(window.rows().len(), 300 + 1000 + STEP);
    assert!(window.rows()[..300].iter().all(|e| e.is_dir));
    assert_eq!(window.rows()[300].name(), "00000.txt");
}

#[test]
fn a_page_that_cannot_be_read_leaves_the_rows_and_can_be_tried_again() {
    let paths: Vec<String> = (0..1100).map(|i| format!("{i:05}.txt")).collect();
    let tree = tree(&paths.iter().map(String::as_str).collect::<Vec<_>>());
    let mut window = opened(&tree, "");
    while window.rows().len() < 1000 {
        window.more(&tree);
    }
    tree.broken
        .set(Some("permission denied: 'x' is not readable"));
    window.more(&tree);
    assert_eq!(window.rows().len(), 1000);
    assert_eq!(window.body(), Body::Rows);
    assert_eq!(
        window.end(),
        End::Trouble("Files is not allowed to look in this folder.")
    );
    tree.broken.set(None);
    window.more(&tree);
    assert_eq!(names(&window), paths);
    assert_eq!(window.end(), End::All);
}

#[test]
fn delete_asks_once_and_then_deletes() {
    let tree = tree(&["a.txt", "b.txt", "art/"]);
    let mut window = opened(&tree, "");
    assert_eq!(window.strip(), None);

    window.press(&tree, "a.txt");
    assert_eq!(window.strip().unwrap().1, Strip::About);
    window.delete(&tree);
    assert_eq!(names(&window), ["art", "a.txt", "b.txt"], "nobody asked");

    window.ask();
    window.keep();
    window.delete(&tree);
    assert_eq!(names(&window), ["art", "a.txt", "b.txt"], "it was kept");

    // To select another file is not to answer for it.
    window.ask();
    window.press(&tree, "b.txt");
    let (entry, strip) = window.strip().unwrap();
    assert_eq!((entry.name(), strip), ("b.txt", Strip::About));

    window.ask();
    assert_eq!(window.strip().unwrap().1, Strip::Asking);
    window.delete(&tree);
    assert_eq!(names(&window), ["art", "a.txt"]);
    assert_eq!(window.strip(), None);
    assert_eq!(*tree.paths.borrow(), ["a.txt", "art/"]);
}

#[test]
fn a_file_that_cannot_be_deleted_stays_and_says_why() {
    let tree = tree(&["a.txt"]);
    let mut window = opened(&tree, "");
    window.press(&tree, "a.txt");
    for (answer, why) in [
        (
            "permission denied: 'Your files' is read-only",
            "Files is not allowed to delete this.",
        ),
        (
            "files.delete-file 'a.txt': the host could not do this",
            "This file could not be deleted.",
        ),
    ] {
        tree.broken.set(Some(answer));
        window.ask();
        window.delete(&tree);
        assert_eq!(window.strip().unwrap().1, Strip::Kept(why));
        assert_eq!(names(&window), ["a.txt"]);
    }
}

#[test]
fn a_file_that_is_no_longer_there_loses_its_row_and_its_delete() {
    let tree = tree(&["a.txt", "b.txt"]);
    let mut window = opened(&tree, "");
    window.press(&tree, "a.txt");
    window.ask();
    tree.broken.set(Some("not found"));
    window.delete(&tree);
    assert_eq!(names(&window), ["b.txt"]);
    let (entry, strip) = window.strip().unwrap();
    assert_eq!((entry.name(), strip), ("a.txt", Strip::Gone));

    // There is nothing left to ask about.
    window.ask();
    assert_eq!(window.strip().unwrap().1, Strip::Gone);

    window.press(&tree, "b.txt");
    assert_eq!(window.strip().unwrap().1, Strip::About);
}

#[test]
fn deleting_the_last_file_leaves_an_empty_folder() {
    let tree = tree(&["Notes/", "Notes/a.txt"]);
    let mut window = opened(&tree, "Notes");
    window.press(&tree, "Notes/a.txt");
    window.ask();
    window.delete(&tree);
    assert_eq!(window.body(), Body::Empty);
    assert_eq!(window.end(), End::All);
    assert_eq!(window.strip(), None);
}

#[test]
fn a_folder_inside_another_is_paged_by_its_own_entries() {
    let mut paths: Vec<String> = (0..2500).map(|i| format!("Photos/{i:05}.jpg")).collect();
    paths.extend(["Photos/".to_owned(), "Zebra.txt".to_owned()]);
    let tree = tree(&paths.iter().map(String::as_str).collect::<Vec<_>>());
    let mut window = opened(&tree, "");
    window.press(&tree, "Photos");
    while window.end() == End::More {
        window.more(&tree);
    }
    let all: Vec<String> = (0..2500).map(|i| format!("{i:05}.jpg")).collect();
    assert_eq!(names(&window), all);
    let after = |i: usize| Some(format!("Photos/{i:05}.jpg"));
    assert_eq!(
        *tree.asked.borrow(),
        [None, None, after(PAGE - 1), after(2 * PAGE - 1)]
    );
}

#[test]
fn a_delete_between_pages_skips_and_repeats_nothing() {
    let mut paths: Vec<String> = (0..1500).map(|i| format!("{i:05}.txt")).collect();
    let tree = tree(&paths.iter().map(String::as_str).collect::<Vec<_>>());
    let mut window = opened(&tree, "");
    while window.rows().len() < 1000 {
        window.more(&tree);
    }
    assert_eq!(tree.asked.borrow().len(), 1);
    // One in the middle, and the one the next page is asked to follow.
    let last = format!("{:05}.txt", PAGE - 1);
    for gone in ["00500.txt", &last] {
        window.press(&tree, gone);
        window.ask();
        window.delete(&tree);
        paths.retain(|p| p != gone);
    }
    while window.end() == End::More {
        window.more(&tree);
    }
    assert_eq!(names(&window), paths);
}

#[test]
fn a_name_is_kept_as_it_is() {
    let odd = [
        "..a.txt",
        ".hidden",
        "a  b.txt",
        "a b.txt",
        "a.tar.gz",
        "<b>&amp;.txt",
    ];
    let tree = tree(&odd);
    let mut window = opened(&tree, "");
    let mut shown = names(&window);
    shown.sort();
    let mut sorted = odd;
    sorted.sort();
    assert_eq!(shown, sorted);

    // Two names a space apart are two files.
    window.press(&tree, "a  b.txt");
    assert_eq!(window.strip().unwrap().0.name(), "a  b.txt");
    window.ask();
    window.delete(&tree);
    assert!(!names(&window).contains(&"a  b.txt"));
    assert!(names(&window).contains(&"a b.txt"));
}

#[test]
fn a_folder_that_is_not_listed_says_why() {
    for (answer, why) in [
        (
            "permission denied: 'x' is not readable",
            "Files is not allowed to look in this folder.",
        ),
        (
            "over the limit: a path is at most 4096 bytes",
            "This folder is over the limit of what Files can list.",
        ),
        ("not a folder", "This folder could not be opened."),
    ] {
        assert_eq!(words::not_listed(answer), why);
    }
}

#[test]
fn a_name_is_drawn_with_its_spaces_and_cannot_push_a_button_away() {
    let css = style::css();
    let rule = |of: &str| {
        let at = css.find(&format!("\n{of}{{")).unwrap();
        css[at..].split('}').next().unwrap().to_owned()
    };
    assert!(rule(".crumb,.name").contains("white-space:pre"));
    assert!(rule(".about .name").contains("white-space:pre-wrap"));
    assert!(!rule(".about").contains("display:flex"), "see `SHEET`");
    for tall in [".about .name", ".path"] {
        assert!(rule(tall).contains("max-height:"), "{tall}");
        assert!(rule(tall).contains("overflow-y:auto"), "{tall}");
    }
}

#[test]
fn sizes_are_in_plain_units() {
    for (bytes, said) in [
        (0, "0 bytes"),
        (1, "1 byte"),
        (999, "999 bytes"),
        (1000, "1.0 kB"),
        (2_449_318, "2.4 MB"),
        (999_949, "999.9 kB"),
        (999_950, "1.0 MB"),
        (3_000_000_000, "3.0 GB"),
        (999_999_999_999, "1.0 TB"),
        (u64::MAX, "18446744.1 TB"),
    ] {
        assert_eq!(words::size(bytes), said);
    }
}

#[test]
fn times_are_how_long_ago_and_then_a_date() {
    const DAY: u64 = 86_400;
    // Noon on the second of March in a leap year.
    let now = 1_709_380_800;
    for (modified, said) in [
        (now + 500, "Just now"),
        (now - 59, "Just now"),
        (now - 60, "1 min ago"),
        (now - 3599, "59 min ago"),
        (now - 3600, "1 hour ago"),
        (now - DAY + 1, "23 hours ago"),
        (now - DAY, "1 day ago"),
        (now - 7 * DAY + 1, "6 days ago"),
        (now - 7 * DAY, "Feb 24"),
        (now - 61 * DAY, "Jan 1"),
        (now - 62 * DAY, "Dec 31, 2023"),
        (951_782_400, "Feb 29, 2000"),
        (0, "Jan 1, 1970"),
    ] {
        assert_eq!(words::when(modified, now), said, "{modified}");
    }
}

#[test]
fn the_sheet_names_only_what_the_tokens_define() {
    let css = style::css();
    let tokens = tokens::css();
    let sheet = &css[tokens.len()..];
    assert!(!sheet.contains('#'), "a colour outside the tokens");
    for used in sheet.split("var(--").skip(1) {
        let name = used.split(')').next().unwrap();
        assert!(tokens.contains(&format!("--{name}:")), "no token {name}");
    }
    for defined in tokens.split("--").skip(1) {
        let name = defined.split(':').next().unwrap();
        assert!(
            sheet.contains(&format!("var(--{name})")),
            "{name} is unused"
        );
    }
}
