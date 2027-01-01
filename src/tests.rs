// SPDX-License-Identifier: AGPL-3.0-or-later

mod across;
mod drawn;
mod drives;
mod folders;
mod rename;

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use kotton_sdk::fs::{
    KeeperKind, LeftOut, LeftOutReason, OutsideState, Transfer, TransferDirection, TransferOutcome,
    TransferState,
};
use kotton_sdk::look;

use crate::choices::{self, Does};
use crate::deleted::{Deleted, Kept, Picked, TRIES};
use crate::drives::{Dir, Drive, Facts, Waiting};
use crate::outside::{is_opened_outside, At, Standing};
use crate::screen::{Go, Screen, Up, TWICE};
use crate::window::{Body, Chosen, End, Entry, Store, Window, NAMES, PAGE, STEP};
use crate::{style, tokens, words};

/// The first drive of each tree. What is kept on a [`Tree`] is of it.
const FIRST: Dir = Dir(1);

/// A drive with a tree of paths, which answers as the contract says, and beside it any `others`. A
/// path ending in `/` is a folder.
#[derive(Default)]
struct Tree {
    /// The drives after the first, each with its own paths and what was deleted there.
    others: Vec<Tree>,
    /// Which drives there are, and what Kotton says of each.
    drives: RefCell<Vec<Drive>>,
    /// Those that are not added.
    waiting: RefCell<Vec<Waiting>>,
    /// The number of each that was asked to be added, in order.
    added: RefCell<Vec<u32>>,
    paths: RefCell<Vec<String>>,
    /// Answered instead, while it is set.
    broken: Cell<Option<&'static str>>,
    /// Whether a listing alone is not answered.
    unread: Cell<bool>,
    /// Answered to an ask for another name, while it is set.
    unnamed: Cell<Option<&'static str>>,
    /// The `after` of each listing asked for.
    asked: RefCell<Vec<Option<String>>>,
    /// What was deleted and is kept: an id and where it was, newest first.
    kept: RefCell<Vec<(String, String)>>,
    /// Whether an ask about what was deleted is refused.
    partial: Cell<bool>,
    /// Answered to an ask for the list of what was deleted, while it is set.
    unlisted: Cell<Option<&'static str>>,
    /// How many pages of that list were asked for.
    pages: Cell<usize>,
    /// What each ask for a transfer named, in order.
    transfers: RefCell<Vec<String>>,
    /// Answered to such an ask, while it is set.
    unasked: Cell<Option<&'static str>>,
    /// How the transfer stands. An ask changes nothing of it, as with Kotton, which takes the ask
    /// once the click is answered.
    transfer: RefCell<Option<Transfer>>,
    /// Each ask to open a file outside, and each word that the person is done, in order.
    outside_asks: RefCell<Vec<String>>,
    /// How the files asked for stand. Asking changes nothing of it here either.
    outside: RefCell<Vec<Standing>>,
    /// Whether a file open before the start was cut short, until that is asked.
    cut_short: Cell<bool>,
    /// How many times it was asked.
    cut_short_asks: Cell<usize>,
    /// Each call but that one, in order, by the name it has in [`Store`].
    calls: RefCell<Vec<&'static str>>,
    /// The drive of each of those that is of one.
    of: RefCell<Vec<(&'static str, Dir)>>,
    /// When what is deleted next was deleted. It stays with the file's place in `kept`.
    now: Cell<u64>,
    times: RefCell<Vec<(String, u64)>>,
}

impl Tree {
    /// Note a call, and find the drive it is of.
    fn on(&self, call: &'static str, dir: Dir) -> &Tree {
        self.calls.borrow_mut().push(call);
        self.of.borrow_mut().push((call, dir));
        match dir.0 {
            0 => panic!("{call} of no drive"),
            1 => self,
            n => &self.others[n as usize - 2],
        }
    }

    /// Take a file out of the tree and keep it.
    fn keep(&self, path: &str) {
        self.paths.borrow_mut().retain(|p| p != path);
        let mut kept = self.kept.borrow_mut();
        let id = format!("id{}", kept.len());
        self.times.borrow_mut().push((id.clone(), self.now.get()));
        kept.insert(0, (id, path.to_owned()));
    }

    fn deleted_at(&self, id: &str) -> u64 {
        let times = self.times.borrow();
        times
            .iter()
            .find(|(of, _)| of == id)
            .map_or(0, |(_, at)| *at)
    }

    fn ask_transfer(&self, of: String) -> Result<(), String> {
        self.transfers.borrow_mut().push(of);
        self.unasked.get().map_or(Ok(()), |why| Err(why.to_owned()))
    }

    fn ask_outside(&self, of: String) -> Result<(), String> {
        self.outside_asks.borrow_mut().push(of);
        self.unasked.get().map_or(Ok(()), |why| Err(why.to_owned()))
    }

    fn may(&self) -> Result<(), String> {
        match self.broken.get() {
            _ if self.partial.get() => Err("permission denied: not the whole tree".to_owned()),
            Some(why) => Err(why.to_owned()),
            None => Ok(()),
        }
    }
}

/// What Kotton says of a drive that this device keeps.
fn here(name: &str) -> Option<Facts> {
    Some(Facts {
        name: name.to_owned(),
        kept_by: KeeperKind::ThisDevice,
        keeper: Some("Desk PC".to_owned()),
    })
}

fn drive(dir: Dir, facts: Option<Facts>) -> Drive {
    Drive {
        dir,
        label: "Drive".to_owned(),
        facts,
        writes: true,
    }
}

fn tree(paths: &[&str]) -> Tree {
    Tree {
        paths: RefCell::new(paths.iter().map(|p| p.to_string()).collect()),
        drives: RefCell::new(vec![drive(FIRST, here(HOME))]),
        ..Tree::default()
    }
}

/// What the first drive is called.
const HOME: &str = "Home";

/// The window as Files starts, over the top of the first drive.
fn started(tree: &Tree) -> Screen {
    let mut screen = Screen::default();
    screen.look(tree, true);
    screen
}

impl Store for Tree {
    fn drives(&self) -> Vec<Drive> {
        self.calls.borrow_mut().push("drives");
        self.drives.borrow().clone()
    }

    fn available_drives(&self) -> Vec<Waiting> {
        self.calls.borrow_mut().push("available_drives");
        self.waiting.borrow().clone()
    }

    fn list(&self, dir: Dir, folder: &str, after: Option<&str>) -> Result<Vec<Entry>, String> {
        let on = self.on("list", dir);
        on.asked.borrow_mut().push(after.map(str::to_owned));
        if let Some(why) = on.broken.get() {
            return Err(why.to_owned());
        }
        if on.unread.get() {
            return Err("the host could not do this".to_owned());
        }
        let beneath = match folder {
            "" => String::new(),
            folder => format!("{folder}/"),
        };
        let mut found: Vec<Entry> = on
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

    fn make_folder(&self, dir: Dir, folder: &str) -> Result<(), String> {
        let on = self.on("make_folder", dir);
        if let Some(why) = on.broken.get() {
            return Err(why.to_owned());
        }
        let mut paths = on.paths.borrow_mut();
        let made = format!("{folder}/");
        if paths.iter().any(|p| p == folder || p.starts_with(&made)) {
            return Err("already exists".to_owned());
        }
        paths.push(made);
        Ok(())
    }

    fn rename(&self, dir: Dir, path: &str, name: &str) -> Result<(), String> {
        let on = self.on("rename", dir);
        if let Some(why) = on.unnamed.get() {
            return Err(why.to_owned());
        }
        let to = match path.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/{name}"),
            None => name.to_owned(),
        };
        let mut paths = on.paths.borrow_mut();
        let is_at = |p: &str, at: &str| {
            let rest = p.strip_prefix(at);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        if paths.iter().any(|p| is_at(p, &to)) {
            return Err("already exists".to_owned());
        }
        for p in paths.iter_mut().filter(|p| is_at(p, path)) {
            *p = format!("{to}{}", &p[path.len()..]);
        }
        Ok(())
    }

    fn delete(&self, dir: Dir, file: &str) -> Result<(), String> {
        let on = self.on("delete", dir);
        if let Some(why) = on.broken.get() {
            return Err(why.to_owned());
        }
        on.keep(file);
        Ok(())
    }

    fn delete_folder(&self, dir: Dir, folder: &str) -> Result<(), String> {
        let on = self.on("delete_folder", dir);
        if let Some(why) = on.broken.get() {
            return Err(why.to_owned());
        }
        let beneath = format!("{folder}/");
        let all = on.paths.borrow().clone();
        for path in all.iter().filter(|p| p.starts_with(&beneath)) {
            if path.ends_with('/') {
                on.paths.borrow_mut().retain(|p| p != path);
            } else {
                on.keep(path);
            }
        }
        Ok(())
    }

    fn deleted(&self, dir: Dir, after: Option<&str>, limit: usize) -> Result<Vec<Kept>, String> {
        let on = self.on("deleted", dir);
        on.may()?;
        on.pages.set(on.pages.get() + 1);
        if let Some(why) = on.unlisted.get() {
            return Err(why.to_owned());
        }
        let kept = on.kept.borrow();
        let from = match after {
            Some(after) => 1 + kept.iter().position(|k| k.0 == after).ok_or("not found")?,
            None => 0,
        };
        let page = kept[from..].iter().take(limit);
        Ok(page
            .map(|(id, path)| Kept {
                dir,
                id: id.clone(),
                path: path.clone(),
                size: 5,
                deleted: on.deleted_at(id),
                expires: 0,
            })
            .collect())
    }

    fn put_back(&self, dir: Dir, id: &str, other_name: Option<&str>) -> Result<bool, String> {
        let on = self.on("put_back", dir);
        on.may()?;
        let mut kept = on.kept.borrow_mut();
        let Some(at) = kept.iter().position(|k| k.0 == id) else {
            return Ok(false);
        };
        let was = &kept[at].1;
        let path = match (other_name, was.rsplit_once('/')) {
            (None, _) => was.clone(),
            (Some(other), None) => other.to_owned(),
            (Some(other), Some((folder, _))) => format!("{folder}/{other}"),
        };
        let mut paths = on.paths.borrow_mut();
        if paths.contains(&path) || paths.contains(&format!("{path}/")) {
            return Ok(false);
        }
        paths.push(path);
        kept.remove(at);
        Ok(true)
    }

    fn delete_now(&self, dir: Dir, id: &str) -> Result<(), String> {
        let on = self.on("delete_now", dir);
        on.may()?;
        on.kept.borrow_mut().retain(|k| k.0 != id);
        Ok(())
    }

    fn import_into(&self, dir: Dir, folder: &str) -> Result<(), String> {
        self.on("import_into", dir);
        self.ask_transfer(format!("into {folder:?}"))
    }

    fn export_copy(&self, dir: Dir, files: &[String]) -> Result<(), String> {
        self.on("export_copy", dir);
        self.ask_transfer(format!("out {files:?}"))
    }

    fn copy_to(&self, what: &At, to: &At) -> Result<(), String> {
        self.on("copy_to", what.dir);
        self.ask_transfer(format!(
            "copy {} to {}",
            what.dir.row(&what.path),
            to.dir.row(&to.path)
        ))
    }

    fn move_to(&self, what: &At, to: &At) -> Result<(), String> {
        self.on("move_to", what.dir);
        self.ask_transfer(format!(
            "move {} to {}",
            what.dir.row(&what.path),
            to.dir.row(&to.path)
        ))
    }

    fn stop_transfer(&self) -> Result<(), String> {
        self.ask_transfer("stop".to_owned())
    }

    fn transfer(&self) -> Option<Transfer> {
        self.calls.borrow_mut().push("transfer");
        self.transfer.borrow().clone()
    }

    fn open_outside(&self, at: &At) -> Result<(), String> {
        self.on("open_outside", at.dir);
        self.ask_outside(format!("open {}", at.path))
    }

    fn close_outside(&self, at: &At) -> Result<(), String> {
        self.on("close_outside", at.dir);
        self.ask_outside(format!("done {}", at.path))
    }

    fn ask_new_drive(&self) -> Result<(), String> {
        self.calls.borrow_mut().push("ask_new_drive");
        self.unasked.get().map_or(Ok(()), |why| Err(why.to_owned()))
    }

    fn ask_add_drive(&self, drive: u32) -> Result<(), String> {
        self.calls.borrow_mut().push("ask_add_drive");
        self.added.borrow_mut().push(drive);
        self.unasked.get().map_or(Ok(()), |why| Err(why.to_owned()))
    }

    fn ask_drive_settings(&self, dir: Dir) -> Result<(), String> {
        self.on("ask_drive_settings", dir);
        self.unasked.get().map_or(Ok(()), |why| Err(why.to_owned()))
    }

    fn outside(&self, dir: Dir) -> Vec<Standing> {
        self.on("outside", dir);
        let files = self.outside.borrow();
        files.iter().filter(|f| f.at.dir == dir).cloned().collect()
    }

    fn outside_cut_short(&self) -> bool {
        self.cut_short_asks.set(self.cut_short_asks.get() + 1);
        self.cut_short.replace(false)
    }
}

fn opened(tree: &Tree, folder: &str) -> Window {
    let mut window = Window::of(FIRST);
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
    assert_eq!(path, [("Photos", "Photos"), ("Trip", "Photos/Trip")]);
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
    assert_eq!(window.chosen(), None);

    window.press(&tree, "a.txt");
    assert_eq!(window.chosen().unwrap().1, Chosen::Quiet);
    window.delete(&tree);
    assert_eq!(names(&window), ["art", "a.txt", "b.txt"], "nobody asked");

    window.ask();
    window.keep();
    window.delete(&tree);
    assert_eq!(names(&window), ["art", "a.txt", "b.txt"], "it was kept");

    // To select another file is not to answer for it.
    window.ask();
    window.press(&tree, "b.txt");
    let (entry, strip) = window.chosen().unwrap();
    assert_eq!((entry.name(), strip), ("b.txt", Chosen::Quiet));

    window.ask();
    assert_eq!(window.chosen().unwrap().1, Chosen::Asking);
    window.delete(&tree);
    assert_eq!(names(&window), ["art", "a.txt"]);
    assert_eq!(window.chosen(), None);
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
        assert_eq!(window.chosen().unwrap().1, Chosen::Kept(why));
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
    let (entry, strip) = window.chosen().unwrap();
    assert_eq!((entry.name(), strip), ("a.txt", Chosen::Gone));

    // There is nothing left to ask about.
    window.ask();
    assert_eq!(window.chosen().unwrap().1, Chosen::Gone);

    window.press(&tree, "b.txt");
    assert_eq!(window.chosen().unwrap().1, Chosen::Quiet);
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
    assert_eq!(window.chosen(), None);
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
fn a_file_that_appears_or_leaves_is_seen_without_leaving_the_folder() {
    let tree = tree(&["Notes/", "Notes/b.txt", "Notes/c.txt"]);
    let mut window = opened(&tree, "Notes");
    window.press(&tree, "Notes/c.txt");
    assert!(!window.refresh(&tree), "nothing had changed");

    tree.paths.borrow_mut().push("Notes/a.txt".to_owned());
    tree.paths.borrow_mut().push("Notes/d.txt".to_owned());
    tree.paths.borrow_mut().retain(|p| p != "Notes/b.txt");
    assert!(window.refresh(&tree));
    assert_eq!(names(&window), ["a.txt", "c.txt", "d.txt"]);
    let (entry, strip) = window.chosen().unwrap();
    assert_eq!((entry.name(), strip), ("c.txt", Chosen::Quiet));
    assert_eq!(window.folder(), "Notes");
    assert_eq!(*tree.asked.borrow(), [None, None, None], "one page each");
    assert_eq!(window.listings(), 3);

    tree.paths.borrow_mut().retain(|p| p == "Notes/");
    assert!(window.refresh(&tree));
    assert_eq!(window.body(), Body::Empty);
    tree.paths.borrow_mut().push("Notes/e.txt".to_owned());
    assert!(window.refresh(&tree));
    assert_eq!(names(&window), ["e.txt"]);
}

#[test]
fn a_question_stands_while_its_file_does() {
    let tree = tree(&["a.txt", "b.txt"]);
    let mut window = opened(&tree, "");
    window.press(&tree, "a.txt");
    window.ask();
    tree.paths.borrow_mut().push("c.txt".to_owned());
    window.refresh(&tree);
    assert_eq!(window.chosen().unwrap().1, Chosen::Asking);

    tree.paths.borrow_mut().retain(|p| p != "a.txt");
    window.refresh(&tree);
    let (entry, strip) = window.chosen().unwrap();
    assert_eq!((entry.name(), strip), ("a.txt", Chosen::Gone));
    window.delete(&tree);
    assert_eq!(names(&window), ["b.txt", "c.txt"]);

    // A folder of its name is not the file.
    tree.paths.borrow_mut().push("a.txt/".to_owned());
    window.refresh(&tree);
    assert_eq!(window.chosen().unwrap().1, Chosen::Gone);
    tree.paths.borrow_mut().retain(|p| p != "a.txt/");
    tree.paths.borrow_mut().push("a.txt".to_owned());
    window.refresh(&tree);
    assert_eq!(window.chosen().unwrap().1, Chosen::Quiet);
}

#[test]
fn reading_again_keeps_the_rows_drawn_and_reads_no_further() {
    let all: Vec<String> = (0..5000).map(|i| format!("{i:05}.txt")).collect();
    let tree = tree(&all.iter().map(String::as_str).collect::<Vec<_>>());
    let mut window = opened(&tree, "");
    window.refresh(&tree);
    assert_eq!(window.rows().len(), STEP);
    assert_eq!(window.end(), End::More);

    while window.rows().len() < 1200 {
        window.more(&tree);
    }
    let last = window.rows().last().unwrap().path.clone();
    for i in 0..3 {
        tree.paths.borrow_mut().push(format!("00000 {i}.txt"));
        tree.asked.borrow_mut().clear();
        assert!(window.refresh(&tree));
        assert_eq!(window.rows().last().unwrap().path, last);
        // Two pages were read before. Three hold them once a file is among them.
        assert_eq!(tree.asked.borrow().len(), 3);
    }
    while window.end() == End::More {
        window.more(&tree);
    }
    let mut all = tree.paths.borrow().clone();
    all.sort();
    assert_eq!(names(&window), all, "none is skipped or repeated");
}

#[test]
fn a_folder_that_grows_past_a_page_is_still_read_a_part_at_a_time() {
    let tree = tree(&["a.txt"]);
    let mut window = opened(&tree, "");
    tree.paths
        .borrow_mut()
        .extend((0..3000).map(|i| format!("b{i:05}.txt")));
    window.refresh(&tree);
    assert_eq!(tree.asked.borrow().len(), 2);
    assert_eq!(window.rows().len(), STEP);
    assert_eq!(window.end(), End::More);
    while window.end() == End::More {
        window.more(&tree);
    }
    assert_eq!(window.rows().len(), 3001);
}

#[test]
fn rows_that_cannot_be_read_again_stay_and_say_so() {
    let tree = tree(&["a.txt", "b.txt"]);
    let mut window = opened(&tree, "");
    tree.broken.set(Some("the host could not do this"));
    assert!(window.refresh(&tree));
    assert!(!window.refresh(&tree), "it is said already");
    assert_eq!(names(&window), ["a.txt", "b.txt"]);
    let why = "This folder could not be opened.";
    assert_eq!(window.end(), End::Trouble(why));

    // To try again reads again.
    window.more(&tree);
    assert_eq!(window.end(), End::Trouble(why));
    tree.broken.set(None);
    tree.paths.borrow_mut().push("c.txt".to_owned());
    window.more(&tree);
    assert_eq!(names(&window), ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(window.end(), End::All);

    // A folder that never opened is drawn once it can be read.
    tree.broken.set(Some("the host could not do this"));
    window.open(&tree, "");
    assert_eq!(window.body(), Body::Trouble(why));
    tree.broken.set(None);
    assert!(window.refresh(&tree));
    assert_eq!(names(&window), ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(window.end(), End::All);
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
    assert_eq!(window.chosen().unwrap().0.name(), "a  b.txt");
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
    let own = tokens::css();
    let sheet = &css[own.len()..];
    assert!(!sheet.contains('#'), "a colour outside the tokens");
    let look = look::css();
    let shared = look.split('}').next().unwrap();
    for used in sheet.split("var(--").skip(1) {
        let name = format!("--{}:", used.split(')').next().unwrap());
        assert!(own.contains(&name) || shared.contains(&name), "no {name}");
    }
    for defined in own.split("--").skip(1) {
        let name = defined.split(':').next().unwrap();
        assert!(
            !shared.contains(&format!("--{name}:")),
            "{name} is the kit's"
        );
        assert!(
            sheet.contains(&format!("var(--{name})")),
            "{name} is unused"
        );
    }
}

#[test]
fn each_question_says_what_comes_of_a_yes() {
    let says = |is_dir, open| words::delete("Trip", is_dir, open);
    let asks = "Delete “Trip”?".to_owned();
    for (is_dir, open, words) in [
        (false, false, "It stays in Trash for 30 days."),
        (true, false, "Its files stay in Trash for 30 days."),
        (
            false,
            true,
            "It’s open externally. Later saves won’t come back.",
        ),
        (
            true,
            true,
            "A file in it is open externally. Later saves won’t come back.",
        ),
    ] {
        assert_eq!(says(is_dir, open), (asks.clone(), words));
    }
    let now = ("Delete “Trip” now?".to_owned(), "This can’t be undone.");
    assert_eq!(words::delete_now("Trip"), now);
}

#[test]
fn a_long_place_shows_its_last_folder() {
    for (place, said) in [
        ("", ""),
        ("Documents", "Documents"),
        ("Photos/2026", "Photos/2026"),
        ("Photos/Trip to the sea", "…/Trip to the…"),
        ("Documents/Taxes", "…/Taxes"),
        // One folder has nothing above it to leave out.
        ("Receipts from the spring", "Receipts from…"),
        // The limit is of characters, not bytes.
        ("Été/Forêt ébène", "…/Forêt ébène"),
        ("Été/Forêt noir", "Été/Forêt noir"),
    ] {
        assert_eq!(words::short_place(place), said, "{place}");
    }
}

#[test]
fn a_place_of_the_limit_is_shown_whole() {
    let place = "Photos/Holiday";
    assert_eq!(place.chars().count(), words::PLACE_MAX);
    assert_eq!(words::short_place(place), place);
    assert_eq!(words::short_place("Documents/Taxes"), "…/Taxes");
}

#[test]
fn a_place_still_too_long_ends_in_a_mark() {
    let single = "Receipts from the spring".to_owned();
    let nested = "Photos/Receipts from the spring".to_owned();
    for (place, start) in [
        (single, "Receipts"),
        (nested, "…/Receipts"),
        ("写真".repeat(20), "写真"),
        (format!("a/{}", "🌊".repeat(20)), "…/🌊"),
    ] {
        let said = words::short_place(&place);
        assert!(said.starts_with(start) && said.ends_with('…'), "{said}");
        assert_eq!(said.chars().count(), words::PLACE_MAX, "{said}");
    }
}

#[test]
fn a_folder_is_deleted_in_one_step_and_the_one_above_it_opens() {
    let tree = tree(&["Photos/", "Photos/Trip/", "Photos/Trip/sea.jpg", "a.txt"]);
    let mut window = opened(&tree, "");
    window.ask_folder();
    assert_eq!(window.chosen(), None, "the top is not asked about");

    window.open(&tree, "Photos/Trip");
    window.ask_folder();
    let (entry, strip) = window.chosen().unwrap();
    assert_eq!((entry.name(), strip), ("Trip", Chosen::Asking));
    window.refresh(&tree);
    tree.paths.borrow_mut().push("Photos/Trip/b.jpg".to_owned());
    window.refresh(&tree);
    assert_eq!(window.chosen().unwrap().1, Chosen::Asking);
    window.keep();
    assert_eq!(window.chosen(), None);
    window.delete(&tree);
    assert_eq!(names(&window), ["b.jpg", "sea.jpg"], "it was kept");

    tree.broken.set(Some("the host could not do this"));
    window.ask_folder();
    window.delete(&tree);
    let why = "This folder could not be deleted.";
    assert_eq!(window.chosen().unwrap().1, Chosen::Kept(why));
    tree.broken.set(None);
    window.ask();
    window.delete(&tree);
    assert_eq!(window.folder(), "Photos");
    assert_eq!(window.body(), Body::Empty);
    assert_eq!(window.chosen(), None);
    assert_eq!(*tree.paths.borrow(), ["Photos/", "a.txt"]);
    assert_eq!(tree.kept.borrow().len(), 2);
}

fn sidebar(screen: &Screen) -> Vec<(String, bool)> {
    let rows = screen.sidebar().into_iter();
    rows.map(|side| (side.name, side.here)).collect()
}

fn row(name: &str, is_here: bool) -> (String, bool) {
    (name.to_owned(), is_here)
}

#[test]
fn the_sidebar_marks_where_the_person_is_and_has_no_row_for_a_folder() {
    let tree = tree(&["Documents/", "Photos/", "Photos/Trip/"]);
    let mut screen = started(&tree);
    let rows = |home, trash| [row(HOME, home), row(words::DELETED, trash)];
    assert_eq!(sidebar(&screen), rows(true, false));
    assert!(!screen.look(&tree, false), "nothing had changed");
    screen.go(&tree, &Go::Folder("Photos/Trip".to_owned()));
    assert_eq!(sidebar(&screen), rows(true, false));
    let path: Vec<_> = screen.path().into_iter().map(|(name, _)| name).collect();
    assert_eq!(path, [HOME, "Photos", "Trip"]);
    assert_eq!(screen.path()[0].1, Go::Drive(FIRST));

    screen.go(&tree, &Go::Deleted);
    assert_eq!(sidebar(&screen), rows(false, true));
    let trash = (words::DELETED.to_owned(), Go::Deleted);
    assert_eq!(screen.path(), [trash]);
}

#[test]
fn recently_deleted_is_there_only_for_who_may_see_it() {
    let tree = tree(&["a.txt"]);
    tree.partial.set(true);
    let mut screen = started(&tree);
    assert_eq!(sidebar(&screen), [row(HOME, true)]);

    tree.partial.set(false);
    assert!(screen.look(&tree, false));
    assert_eq!(sidebar(&screen).len(), 2);

    // An ask that fails says nothing of what may be asked.
    screen.go(&tree, &Go::Deleted);
    tree.broken.set(Some("the host could not do this"));
    screen.look(&tree, false);
    assert_eq!(sidebar(&screen).len(), 2);
    let why = "What was deleted could not be read.";
    let body = |screen: &Screen| screen.deleted.as_ref().map(Deleted::body);
    assert_eq!(body(&screen), Some(Body::Trouble(why)));

    // Taken back while it is on show, it leaves for the person's files and says nothing.
    tree.broken.set(None);
    tree.partial.set(true);
    assert!(screen.look(&tree, false));
    assert!(screen.deleted.is_none());
    assert_eq!(sidebar(&screen), [row(HOME, true)]);
    assert_eq!(names(&screen.window), ["a.txt"]);
}

#[test]
fn a_click_that_listed_is_known_from_one_that_did_not() {
    let tree = tree(&["a.txt"]);
    let mut screen = started(&tree);
    let mut last = screen.listings();
    let top = Go::Folder(String::new());
    for to in [&top, &Go::Deleted, &Go::Deleted, &top, &top] {
        screen.go(&tree, to);
        assert!(screen.listings() > last);
        last = screen.listings();
        screen.look(&tree, true);
        assert_eq!(screen.listings(), last);
    }
}

fn kept(paths: &[&str], deleted: &[&str]) -> (Tree, Deleted) {
    let tree = tree(&[]);
    for path in deleted.iter().rev() {
        tree.keep(path);
    }
    let there = paths.iter().map(|p| p.to_string());
    tree.paths.borrow_mut().extend(there);
    let list = Deleted::open(&tree, vec![FIRST]);
    (tree, list)
}

fn places(deleted: &Deleted) -> Vec<&str> {
    deleted.rows().iter().map(|f| f.path.as_str()).collect()
}

fn press(deleted: &mut Deleted, path: &str) {
    let file = deleted.rows().iter().find(|f| f.path == path).unwrap();
    let row = file.row();
    deleted.press(&row);
}

#[test]
fn a_deleted_file_goes_back_where_it_was() {
    let (tree, mut deleted) = kept(&["Notes/"], &["Notes/b.txt", "a.txt"]);
    assert_eq!(places(&deleted), ["Notes/b.txt", "a.txt"]);
    let file = &deleted.rows()[0];
    assert_eq!((file.name(), file.place()), ("b.txt", "Notes"));
    let file = &deleted.rows()[1];
    assert_eq!((file.name(), file.place()), ("a.txt", ""));
    assert_eq!(deleted.picked(), None);

    press(&mut deleted, "Notes/b.txt");
    deleted.put_back(&tree);
    assert_eq!(places(&deleted), ["a.txt"]);
    assert_eq!(deleted.picked(), None);
    assert_eq!(*tree.paths.borrow(), ["Notes/", "Notes/b.txt"]);

    press(&mut deleted, "a.txt");
    deleted.put_back(&tree);
    assert_eq!(deleted.body(), Body::Empty);
}

#[test]
fn where_its_place_is_taken_both_can_be_kept() {
    let there = ["Notes/", "Notes/b.txt", "Notes/b (2).txt"];
    let (tree, mut deleted) = kept(&there, &["Notes/b.txt"]);
    press(&mut deleted, "Notes/b.txt");
    deleted.keep_both(&tree);
    assert_eq!(deleted.picked().unwrap().1, Picked::Quiet, "nobody asked");
    deleted.put_back(&tree);
    assert_eq!(deleted.picked().unwrap().1, Picked::Taken);
    deleted.cancel();
    assert_eq!(places(&deleted), ["Notes/b.txt"], "it was left");

    deleted.put_back(&tree);
    deleted.keep_both(&tree);
    assert_eq!(deleted.body(), Body::Empty);
    assert_eq!(tree.paths.borrow().last().unwrap(), "Notes/b (3).txt");
}

#[test]
fn a_file_with_no_free_name_stays_deleted_and_says_so() {
    let mut there = vec!["b.txt".to_owned()];
    there.extend((2..2 + TRIES).map(|n| words::another("b.txt", n)));
    let there: Vec<&str> = there.iter().map(String::as_str).collect();
    let (tree, mut deleted) = kept(&there, &["b.txt"]);
    press(&mut deleted, "b.txt");
    deleted.put_back(&tree);
    deleted.keep_both(&tree);
    let failed = Picked::Failed("This file could not be put back.");
    assert_eq!(deleted.picked().unwrap().1, failed);
    assert_eq!(places(&deleted), ["b.txt"]);
}

#[test]
fn a_file_that_is_no_longer_kept_is_not_said_to_be_in_the_way() {
    let (tree, mut deleted) = kept(&[], &["a.txt", "b.txt"]);
    press(&mut deleted, "a.txt");
    tree.kept.borrow_mut().remove(0);
    deleted.put_back(&tree);
    assert_eq!(deleted.picked().unwrap().1, Picked::Gone);
    assert_eq!(places(&deleted), ["b.txt"]);
    deleted.ask();
    assert_eq!(deleted.picked().unwrap().1, Picked::Gone);
}

#[test]
fn only_a_file_found_in_the_list_again_is_said_to_have_its_place_taken() {
    let all: Vec<String> = (0..3000).map(|i| format!("{i:05}.txt")).collect();
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let (tree, mut deleted) = kept(&["00100.txt"], &all);
    let mut put_back = |path: &str, unlisted| {
        press(&mut deleted, path);
        tree.unlisted.set(unlisted);
        tree.pages.set(0);
        deleted.put_back(&tree);
        let drawn = places(&deleted).contains(&path);
        (deleted.picked().unwrap().1, drawn, tree.pages.get())
    };
    assert_eq!(put_back("00100.txt", None), (Picked::Taken, true, 1));
    let failed = Picked::Failed("This file could not be put back.");
    let broken = Some("the host could not do this");
    assert_eq!(put_back("00100.txt", broken), (failed, true, 1));

    tree.kept.borrow_mut().retain(|k| k.1 != "00101.txt");
    assert_eq!(put_back("00101.txt", broken), (failed, true, 1));
    assert_eq!(put_back("00101.txt", None), (Picked::Gone, false, 3));
}

#[test]
fn what_is_in_the_way_is_said_of_the_file_and_of_its_folder() {
    let (tree, mut deleted) = kept(&["Notes"], &["Notes/b.txt", "a.txt"]);
    let said = |file: &Kept| words::taken(file, HOME).0;
    assert_eq!(
        said(&deleted.rows()[0]),
        "“b.txt” can’t go back to “Notes”: something else is there now."
    );
    assert_eq!(
        said(&deleted.rows()[1]),
        "“a.txt” can’t go back to “Home”: something else is there now."
    );
    press(&mut deleted, "a.txt");
    tree.paths.borrow_mut().push("a.txt".to_owned());
    deleted.put_back(&tree);
    assert_eq!(deleted.picked().unwrap().1, Picked::Taken);
}

/// Each kind of question on a screen of its own, with what opens it and what says yes to it.
fn questions() -> Vec<(Tree, Screen, Does, Does)> {
    let there = ["a.txt", "Notes/", "Notes/b.txt"];
    let shown = |to: Go, select: &str, asks, confirms| {
        let tree = tree(&there);
        tree.keep("a.txt");
        tree.paths.borrow_mut().push("a.txt".to_owned());
        let mut screen = started(&tree);
        screen.go(&tree, &to);
        screen.look(&tree, true);
        match &mut screen.deleted {
            Some(deleted) => press(deleted, select),
            None => screen.window.press(&tree, select),
        }
        (tree, screen, asks, confirms)
    };
    let top = || Go::Folder(String::new());
    vec![
        shown(top(), "a.txt", Does::Ask, Does::Delete),
        shown(top(), "Notes", Does::AskFolder, Does::Delete),
        shown(Go::Deleted, "a.txt", Does::Ask, Does::Delete),
        shown(Go::Deleted, "a.txt", Does::PutBack, Does::KeepBoth),
    ]
}

/// Whether there is a question on show.
fn asked(screen: &Screen) -> bool {
    screen.question().is_some()
}

#[test]
fn a_question_takes_a_yes_only_half_a_second_after_it_is_asked() {
    let start = Instant::now();
    let at = |ms| move || start + Duration::from_millis(ms);
    for (tree, mut screen, asks, confirms) in questions() {
        let what = format!("{asks:?} then {confirms:?}, {:?}", screen.path().last());
        let held = |tree: &Tree| (tree.paths.borrow().clone(), tree.kept.borrow().clone());
        let before = held(&tree);
        screen.act(&tree, confirms, at(9000));
        assert_eq!(held(&tree), before, "{what}: nobody asked");

        screen.act(&tree, asks, at(10_000));
        assert!(asked(&screen), "{what}");
        for early in [10_000, 10_100, 10_499] {
            screen.act(&tree, confirms, at(early));
            assert!(asked(&screen), "{what}: the question stands");
            assert_eq!(held(&tree), before, "{what}: nothing is done");
            // What follows when the person turns to the window.
            screen.look(&tree, false);
        }
        screen.act(&tree, Does::Cancel, at(10_500));
        assert!(!asked(&screen), "{what}: it was cancelled");

        // Each question waits for itself, and Cancel for nothing.
        screen.act(&tree, asks, at(20_000));
        screen.act(&tree, Does::Cancel, at(20_000));
        assert!(!asked(&screen), "{what}: Cancel answers at once");
        assert_eq!(held(&tree), before, "{what}");
        screen.act(&tree, asks, at(20_100));
        screen.act(&tree, confirms, at(20_550));
        assert!(asked(&screen), "{what}: the question before had waited");
        screen.look(&tree, false);
        screen.act(&tree, confirms, at(20_700));
        assert!(!asked(&screen), "{what}: it was answered");
        assert_ne!(held(&tree), before, "{what}");
    }
}

#[test]
fn a_slow_store_takes_none_of_the_wait() {
    let (tree, mut screen, asks, confirms) = questions().pop().unwrap();
    assert_eq!(asks, Does::PutBack);
    let start = Instant::now();
    // It takes two seconds to say that the place is taken.
    let clock = || start + Duration::from_secs(2 * tree.pages.get() as u64);
    tree.pages.set(0);
    screen.act(&tree, asks, clock);
    screen.act(&tree, confirms, || clock() + Duration::from_millis(100));
    assert!(asked(&screen));
}

#[test]
fn every_question_begins_with_cancel_and_ends_in_its_yes() {
    for (tree, mut screen, asks, confirms) in questions() {
        screen.act(&tree, asks, Instant::now);
        let answers = screen.question().unwrap().answers;
        let does: Vec<Does> = answers.iter().map(|c| c.does).collect();
        assert_eq!(does, [Does::Cancel, confirms]);
        assert!(confirms.confirms());
    }
}

#[test]
fn a_button_acts_on_what_the_window_shows() {
    let tree = tree(&["a.txt"]);
    let mut screen = started(&tree);
    // Each time it is asked, a second later.
    let time = Cell::new(Instant::now());
    let clock = || {
        time.set(time.get() + Duration::from_secs(1));
        time.get()
    };
    screen.go(&tree, &Go::Folder(String::new()));
    screen.window.press(&tree, "a.txt");
    for does in [Does::Ask, Does::Cancel, Does::Delete] {
        screen.act(&tree, does, clock);
    }
    assert_eq!(names(&screen.window), ["a.txt"], "nobody said yes");
    screen.act(&tree, Does::Ask, clock);
    screen.act(&tree, Does::Delete, clock);
    assert_eq!(screen.window.body(), Body::Empty);

    screen.go(&tree, &Go::Deleted);
    tree.paths.borrow_mut().push("a.txt".to_owned());
    let mut act = |all: &[Does]| {
        press(screen.deleted.as_mut().unwrap(), "a.txt");
        all.iter().for_each(|does| screen.act(&tree, *does, clock));
        let paths = tree.paths.borrow().len();
        (paths, tree.kept.borrow().len())
    };
    assert_eq!(act(&[Does::PutBack, Does::Cancel, Does::KeepBoth]), (1, 1));
    assert_eq!(act(&[Does::Ask, Does::Cancel, Does::Delete]), (1, 1));
    assert_eq!(act(&[Does::PutBack, Does::KeepBoth]), (2, 0));
    tree.keep("a.txt");
    screen.go(&tree, &Go::Deleted);
    press(screen.deleted.as_mut().unwrap(), "a.txt");
    screen.act(&tree, Does::Ask, clock);
    screen.act(&tree, Does::Delete, clock);
    assert!(tree.kept.borrow().is_empty());
}

#[test]
fn delete_now_asks_first() {
    let (tree, mut deleted) = kept(&[], &["a.txt", "b.txt"]);
    press(&mut deleted, "a.txt");
    deleted.delete_now(&tree);
    deleted.ask();
    deleted.cancel();
    deleted.delete_now(&tree);
    deleted.ask();
    press(&mut deleted, "b.txt");
    deleted.delete_now(&tree);
    assert_eq!(tree.kept.borrow().len(), 2, "nobody said yes");

    deleted.ask();
    tree.broken.set(Some("the host could not do this"));
    deleted.delete_now(&tree);
    let failed = Picked::Failed("This file could not be deleted.");
    assert_eq!(deleted.picked().unwrap().1, failed);
    tree.broken.set(None);
    deleted.ask();
    deleted.delete_now(&tree);
    assert_eq!(places(&deleted), ["a.txt"]);
    assert_eq!(tree.kept.borrow().len(), 1);
    assert_eq!(deleted.picked(), None);
}

#[test]
fn the_deleted_list_is_read_again_and_a_part_at_a_time() {
    let all: Vec<String> = (0..3000).map(|i| format!("{i:05}.txt")).collect();
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let (tree, mut deleted) = kept(&[], &all);
    assert_eq!(places(&deleted), all[..STEP]);
    assert!(!deleted.refresh(&tree), "nothing had changed");
    press(&mut deleted, "00100.txt");
    tree.keep("new.txt");
    assert!(deleted.refresh(&tree));
    assert_eq!(deleted.rows()[0].path, "new.txt");
    assert_eq!(deleted.picked().unwrap().1, Picked::Quiet);

    tree.broken.set(Some("the host could not do this"));
    assert!(deleted.refresh(&tree));
    assert!(!deleted.refresh(&tree), "it is said already");
    assert_eq!(deleted.rows().len(), STEP, "the rows stay");
    tree.broken.set(None);
    deleted.more(&tree);
    assert_eq!(deleted.end(), End::More);
    while deleted.end() == End::More {
        let drawn = deleted.rows().len();
        deleted.more(&tree);
        assert!(deleted.rows().len() <= drawn + STEP);
    }
    assert_eq!(places(&deleted)[1..], all);
    assert_eq!(deleted.end(), End::All);
}

#[test]
fn a_second_name_keeps_the_kind_of_file() {
    for (name, second) in [
        ("letter.pdf", "letter (2).pdf"),
        ("photos.tar.gz", "photos.tar (2).gz"),
        ("notes", "notes (2)"),
        (".hidden", ".hidden (2)"),
    ] {
        assert_eq!(words::another(name, 2), second);
    }
}

#[test]
fn days_since_and_days_left_are_whole() {
    const DAY: u64 = 86_400;
    let now = 100 * DAY;
    for (at, said) in [
        (now + 5, "Today"),
        (now - DAY + 1, "Today"),
        (now - DAY, "Yesterday"),
        (now - 2 * DAY, "2 days ago"),
    ] {
        assert_eq!(words::deleted(at, now), said);
    }
    for (expires, said) in [
        (now - 5, "Gone today"),
        (now, "Gone today"),
        (now + 1, "1 day left"),
        (now + DAY, "1 day left"),
        (now + DAY + 1, "2 days left"),
        (now + 30 * DAY - 9, "30 days left"),
        (now + 30 * DAY, "30 days left"),
    ] {
        assert_eq!(words::left(expires, now), said);
    }
}

use TransferDirection::{BringingIn, SavingOut};

/// How a transfer ended with `copied` files copied and `left` left out, each named.
fn ended(copied: u32, left: &[(&str, LeftOutReason)]) -> TransferOutcome {
    TransferOutcome {
        picked: true,
        copied,
        kept_both: 0,
        left_out: left
            .iter()
            .map(|(name, why)| LeftOut {
                name: name.to_string(),
                why: *why,
            })
            .collect(),
        left_out_count: left.len() as u32,
        cut_short: false,
        refused: None,
        removed: false,
        kept_as: None,
    }
}

/// A folder of the person's with one file in it, on show with that file selected.
fn notes() -> (Tree, Screen) {
    let tree = tree(&["Notes/", "Notes/a.txt"]);
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Folder("Notes".to_owned()));
    screen.press(&tree, "Notes/a.txt");
    screen.look(&tree, true);
    (tree, screen)
}

/// Click a button, and then turn to the window, which reads it all again.
fn click(tree: &Tree, screen: &mut Screen, does: Does) {
    screen.act(tree, does, Instant::now);
    screen.look(tree, false);
}

/// The transfer comes to stand so, and Kotton says that it changed.
fn stands(tree: &Tree, screen: &mut Screen, direction: TransferDirection, state: TransferState) {
    *tree.transfer.borrow_mut() = Some(Transfer { direction, state });
    screen.told(tree);
}

/// The words of a transfer, and whether they are drawn as a problem.
fn said(screen: &Screen) -> Option<(String, bool)> {
    let line = screen.line()?;
    let words = format!("{} {}", line.says, line.more);
    Some((words.trim().to_owned(), line.problem))
}

/// What is said, on a screen that has seen nothing yet, of a transfer that ended so.
fn said_of(direction: TransferDirection, end: TransferOutcome) -> Option<(String, bool)> {
    let (tree, mut screen) = notes();
    let state = TransferState::Over(end);
    stands(&tree, &mut screen, direction, state);
    said(&screen)
}

fn fine(words: &str) -> Option<(String, bool)> {
    Some((words.to_owned(), false))
}

fn trouble(words: &str) -> Option<(String, bool)> {
    Some((words.to_owned(), true))
}

fn says(choices: &[choices::Choice]) -> Vec<&'static str> {
    choices.iter().map(|c| c.says).collect()
}

/// What the menu of what is selected offers.
fn offered(screen: &Screen) -> Vec<&'static str> {
    says(&screen.offers())
}

#[test]
fn with_no_transfer_nothing_is_said_and_both_are_offered() {
    let (tree, mut screen) = notes();
    assert_eq!(said(&screen), None);
    assert!(screen.imports());
    assert_eq!(offered(&screen), OPENS);

    screen.go(&tree, &Go::Folder(String::new()));
    assert!(screen.imports(), "at the top too");
    screen.go(&tree, &Go::Deleted);
    assert!(!screen.imports() && !screen.exports(), "not in Trash");
    for does in [Does::Import, Does::Export] {
        click(&tree, &mut screen, does);
    }
    assert!(tree.transfers.borrow().is_empty());
}

#[test]
fn a_click_asks_at_once_for_the_open_folder_or_the_selected_file() {
    let (tree, mut screen) = notes();
    click(&tree, &mut screen, Does::Import);
    click(&tree, &mut screen, Does::Export);
    screen.go(&tree, &Go::Folder(String::new()));
    click(&tree, &mut screen, Does::Import);
    assert_eq!(
        *tree.transfers.borrow(),
        ["into \"Notes\"", "out [\"Notes/a.txt\"]", "into \"\""]
    );
    // An ask that was taken is not a transfer that is done.
    assert_eq!(said(&screen), None);
}

#[test]
fn a_folder_is_not_exported() {
    let (tree, mut screen) = notes();
    click(&tree, &mut screen, Does::AskFolder);
    tree.broken.set(Some("the host could not do this"));
    screen.window.delete(&tree);
    let stayed = "of a folder that stayed";
    assert_eq!(offered(&screen), ["Rename…", "Delete"], "{stayed}");
    click(&tree, &mut screen, Does::Export);
    assert!(tree.transfers.borrow().is_empty());
}

#[test]
fn while_the_dialog_is_open_nothing_is_said() {
    let (tree, mut screen) = notes();
    click(&tree, &mut screen, Does::Import);
    stands(&tree, &mut screen, BringingIn, TransferState::Choosing);
    assert_eq!(said(&screen), None);
    assert_eq!(offered(&screen), OPENS);
    // One dialog is open already.
    click(&tree, &mut screen, Does::Import);
    click(&tree, &mut screen, Does::Export);
    assert_eq!(tree.transfers.borrow().len(), 1);
    assert_eq!(said(&screen), None);
}

#[test]
fn a_dialog_closed_with_no_pick_leaves_no_line() {
    for way in [BringingIn, SavingOut] {
        let end = TransferOutcome {
            picked: false,
            ..ended(0, &[])
        };
        assert_eq!(said_of(way, end), None);
    }
}

#[test]
fn a_refusal_is_said_in_the_words_it_came_with() {
    let why = "This computer has no file picker Kotton can open.";
    for way in [BringingIn, SavingOut] {
        let end = TransferOutcome {
            picked: false,
            refused: Some(why.to_owned()),
            ..ended(0, &[])
        };
        assert_eq!(said_of(way, end), trouble(why));
    }
}

#[test]
fn an_ask_that_is_not_taken_says_so_in_files_words() {
    let (tree, mut screen) = notes();
    for (does, answer, why) in [
        (
            Does::Import,
            "permission denied: 'Your files' is read-only",
            "Files is not allowed to import files here.",
        ),
        (
            Does::Import,
            "this call has asked for a transfer already",
            "Nothing could be imported.",
        ),
        (
            Does::Export,
            "no file capability",
            "Files is not allowed to export this.",
        ),
        (
            Does::Export,
            "files.export-copy: the host could not do this",
            "This file could not be exported.",
        ),
    ] {
        tree.unasked.set(Some(answer));
        click(&tree, &mut screen, does);
        assert_eq!(said(&screen), trouble(why));
    }
}

#[test]
fn while_files_are_copied_it_is_said_how_many_and_no_other_is_offered() {
    for (way, files, words) in [
        (BringingIn, 12, "Importing 12 files…"),
        (BringingIn, 1, "Importing 1 file…"),
        (SavingOut, 3, "Exporting 3 files…"),
    ] {
        let (tree, mut screen) = notes();
        stands(&tree, &mut screen, way, TransferState::Running(files));
        assert_eq!(said(&screen), fine(words));
        assert!(!screen.imports());
        let offers = ["Rename…", "Open externally…", "Delete"];
        assert_eq!(offered(&screen), offers);

        // It stays said, whatever is clicked.
        click(&tree, &mut screen, Does::Import);
        screen.press(&tree, "Notes/a.txt");
        screen.go(&tree, &Go::Deleted);
        screen.look(&tree, true);
        assert_eq!(said(&screen), fine(words));
        assert!(tree.transfers.borrow().is_empty());
    }
}

#[test]
fn the_list_is_read_again_when_the_transfer_changes() {
    let (tree, mut screen) = notes();
    let comes = |name: &str| tree.paths.borrow_mut().push(format!("Notes/{name}"));
    comes("b.txt");
    let running = calls(&tree, || {
        stands(&tree, &mut screen, BringingIn, TransferState::Running(2));
    });
    assert_eq!(running, ["transfer"], "once, when it is over");
    comes("c.txt");
    let over = TransferState::Over(ended(2, &[]));
    stands(&tree, &mut screen, BringingIn, over.clone());
    assert_eq!(names(&screen.window), ["a.txt", "b.txt", "c.txt"]);

    // The same when a click that has just listed the folder is what finds it changed.
    stands(&tree, &mut screen, BringingIn, TransferState::Running(1));
    comes("d.txt");
    *tree.transfer.borrow_mut() = Some(Transfer {
        direction: BringingIn,
        state: over,
    });
    assert!(screen.look(&tree, true));
    assert_eq!(names(&screen.window).last(), Some(&"d.txt"));
}

#[test]
fn every_file_copied_says_what_became_of_them() {
    let kept_both = |copied, kept_both| TransferOutcome {
        kept_both,
        ..ended(copied, &[])
    };
    for (way, end, words) in [
        (
            BringingIn,
            ended(12, &[]),
            "Imported 12 files. The originals are still on your computer.",
        ),
        (
            BringingIn,
            kept_both(12, 2),
            "Imported 12 files. The originals are still on your computer. \
             2 had names already here and were kept as “name (2)”.",
        ),
        (
            BringingIn,
            kept_both(1, 1),
            "Imported 1 file. The original is still on your computer. \
             1 had a name already here and was kept as “name (2)”.",
        ),
        (
            SavingOut,
            ended(3, &[]),
            "Exported 3 files. The copies are outside Kotton: \
             not sealed, and they won’t follow changes here.",
        ),
        (
            SavingOut,
            kept_both(1, 1),
            "Exported 1 file. The copy is outside Kotton: \
             not sealed, and it won’t follow changes here. \
             1 had a name already there and was saved as “name (2)”.",
        ),
    ] {
        assert_eq!(said_of(way, end), fine(words));
    }
}

#[test]
fn files_left_out_are_named_with_the_reason_and_drawn_as_a_problem() {
    use LeftOutReason::{NameNotUsable, NotAFile, NotReadable, TooLarge};
    let left = [
        ("a.mov", TooLarge),
        ("notes", NotAFile),
        ("c.pdf", NotReadable),
    ];
    assert_eq!(
        said_of(BringingIn, ended(9, &left)),
        trouble(
            "Imported 9 of 12. 3 could not be brought in: “a.mov” is too large; \
             “notes” is not a file; “c.pdf” could not be read."
        )
    );
    assert_eq!(
        said_of(BringingIn, ended(1, &[("a\\b", NameNotUsable)])),
        trouble("Imported 1 of 2. 1 could not be brought in: “a\\b” has a name Kotton can’t use.")
    );
    // An export is named by where it is in the tree.
    let left = [("Notes/a:b", NameNotUsable), ("Notes/c.txt", NotReadable)];
    assert_eq!(
        said_of(SavingOut, ended(1, &left)),
        trouble(
            "Exported 1 of 3. 2 could not be exported: “a:b” has a name this computer can’t use; \
             “c.txt” could not be read."
        )
    );
}

#[test]
fn files_left_out_with_no_name_are_counted() {
    let unnamed = |copied, left: &[_], more| {
        let end = ended(copied, left);
        TransferOutcome {
            left_out_count: end.left_out_count + more,
            ..end
        }
    };
    let left = [("c.pdf", LeftOutReason::NotReadable)];
    for (end, words) in [
        (
            unnamed(9, &left, 2),
            "Imported 9 of 12. 3 could not be brought in: “c.pdf” could not be read; and 2 more.",
        ),
        (
            unnamed(0, &[], 2),
            "Imported 0 of 2. 2 could not be brought in.",
        ),
    ] {
        assert_eq!(said_of(BringingIn, end), trouble(words));
    }
}

#[test]
fn a_place_that_takes_no_more_says_where_it_stopped() {
    use LeftOutReason::{NotReached, NotWritten, TooLarge};
    let after = |n| vec![("later", NotReached); n];
    let stopped = |at, n| [vec![(at, NotWritten)], after(n)].concat();
    assert_eq!(
        said_of(BringingIn, ended(5, &stopped("d.mov", 6))),
        trouble(
            "Imported 5 of 12, then stopped: Kotton could not keep “d.mov”. \
             This device may be out of space. 6 were not reached."
        )
    );
    assert_eq!(
        said_of(SavingOut, ended(1, &stopped("Films/b.mov", 1))),
        trouble(
            "Exported 1 of 3, then stopped: “b.mov” could not be written. \
             The place you picked may be full. 1 was not reached."
        )
    );
    // The last file, and one left out before it.
    let left = [("a.mov", TooLarge), ("d.mov", NotWritten)];
    assert_eq!(
        said_of(BringingIn, ended(0, &left)),
        trouble(
            "Imported 0 of 2, then stopped: Kotton could not keep “d.mov”. \
             This device may be out of space. 1 could not be brought in: “a.mov” is too large."
        )
    );
    // Only so many are named, and the rest are counted.
    let end = TransferOutcome {
        left_out_count: 100,
        ..ended(100, &stopped("d.mov", words::LEFT_OUT_NAMED - 1))
    };
    let (said, _) = said_of(BringingIn, end).unwrap();
    assert!(said.starts_with("Imported 100 of 200, then stopped:"));
    assert!(said.ends_with(" 99 were not reached."), "{said}");
}

#[test]
fn a_transfer_cut_short_is_said_when_files_next_starts() {
    for (way, words) in [
        (
            BringingIn,
            "The last import was cut short. \
             Some files may be missing.",
        ),
        (
            SavingOut,
            "The last export was cut short. Some copies may be missing.",
        ),
    ] {
        let tree = tree(&["a.txt"]);
        *tree.transfer.borrow_mut() = Some(Transfer {
            direction: way,
            state: TransferState::Over(TransferOutcome {
                cut_short: true,
                ..ended(0, &[])
            }),
        });
        // As the app starts.
        let mut screen = started(&tree);
        assert_eq!(said(&screen), trouble(words));
        screen.press(&tree, "a.txt");
        screen.look(&tree, false);
        assert_eq!(said(&screen), None, "once");
    }
}

#[test]
fn how_it_ended_is_said_until_the_next_click_elsewhere() {
    let clicks: [fn(&Tree, &mut Screen); 5] = [
        |tree, screen| screen.press(tree, "Notes/a.txt"),
        |tree, screen| screen.go(tree, &Go::Folder(String::new())),
        |tree, screen| screen.go(tree, &Go::Deleted),
        |tree, screen| screen.more(tree),
        |tree, screen| screen.act(tree, Does::Ask, Instant::now),
    ];
    for click in clicks {
        let (tree, mut screen) = notes();
        let over = TransferState::Over(ended(1, &[]));
        stands(&tree, &mut screen, BringingIn, over);
        // To turn to the window, or to press nothing in it, is no click elsewhere.
        screen.look(&tree, false);
        assert!(said(&screen).is_some());
        // Kotton answers with the same until the next ask, and it is not said again.
        click(&tree, &mut screen);
        screen.look(&tree, false);
        assert_eq!(said(&screen), None);
        screen.told(&tree);
        assert_eq!(said(&screen), None);
    }
}

#[test]
fn the_last_result_is_not_said_of_the_next_ask() {
    let (tree, mut screen) = notes();
    let over = |copied| TransferState::Over(ended(copied, &[]));
    stands(&tree, &mut screen, BringingIn, over(12));
    // Kotton has the ask once the click is answered, and until then answers with the last.
    click(&tree, &mut screen, Does::Import);
    assert_eq!(said(&screen), None);
    stands(&tree, &mut screen, BringingIn, over(1));
    let words = "Imported 1 file. The original is still on your computer.";
    assert_eq!(said(&screen), fine(words));
}

#[test]
fn a_refusal_that_comes_after_the_ask_was_taken_is_said() {
    let why = "This computer has no file picker Kotton can open.";
    for (does, way) in [(Does::Import, BringingIn), (Does::Export, SavingOut)] {
        let (tree, mut screen) = notes();
        let last = TransferState::Over(ended(12, &[]));
        stands(&tree, &mut screen, way, last);
        click(&tree, &mut screen, does);
        assert_eq!(said(&screen), None, "neither the last result nor this one");
        let refused = TransferState::Over(TransferOutcome {
            picked: false,
            refused: Some(why.to_owned()),
            ..ended(0, &[])
        });
        stands(&tree, &mut screen, way, refused);
        assert_eq!(said(&screen), trouble(why));
        assert!(screen.imports() && screen.exports(), "to be asked again");
    }
}

#[test]
fn a_result_leaves_the_question_beneath_it_as_it_was() {
    let (tree, mut screen) = notes();
    stands(&tree, &mut screen, BringingIn, TransferState::Running(1));
    click(&tree, &mut screen, Does::Ask);
    let over = TransferState::Over(ended(1, &[]));
    stands(&tree, &mut screen, BringingIn, over);
    assert!(asked(&screen) && said(&screen).is_some());
}

/// Kotton says that something changed, and answers that the files stand so.
fn stand_outside(tree: &Tree, screen: &mut Screen, files: &[(&str, OutsideState, Option<&str>)]) {
    stand_outside_quietly(tree, files);
    screen.told_outside(tree);
}

/// The files come to stand so, and Kotton has yet to say it.
fn stand_outside_quietly(tree: &Tree, files: &[(&str, OutsideState, Option<&str>)]) {
    let standing = |(path, state, trouble): &(&str, OutsideState, Option<&str>)| Standing {
        at: at(path),
        state: *state,
        saves: 0,
        kept_before: false,
        beside: None,
        trouble: trouble.map(str::to_owned),
    };
    *tree.outside.borrow_mut() = files.iter().map(standing).collect();
}

fn at(path: &str) -> At {
    At {
        dir: FIRST,
        path: path.to_owned(),
    }
}

/// What is told of files opened outside that is a problem: of which, and why.
fn told(screen: &Screen) -> Vec<(&str, &str)> {
    let lines = screen.told_of_outside().iter();
    lines
        .inspect(|line| assert!(line.problem))
        .map(|line| (line.says.as_str(), line.more.as_str()))
        .collect()
}

/// The lines at the bottom of the window, `*` after each that offers Done editing.
fn lines(screen: &Screen) -> Vec<String> {
    let foot = screen.foot();
    let line = |(line, done): &(words::Line, bool)| {
        let words = format!("{} {}", line.says, line.more);
        format!("{}{}", words.trim(), if *done { " *" } else { "" })
    };
    foot.lines.iter().map(line).collect()
}

const A: &str = "Notes/a.txt";
/// The row in Trash of the first file deleted.
const ID0: &str = "1:id0";
const OPENS: [&str; 4] = ["Rename…", "Open externally…", "Export…", "Delete"];
const DONE: [&str; 3] = ["Done editing", "Export…", "Delete"];

#[test]
fn each_state_has_its_menu_and_its_line() {
    let held = "a.txt A program is still using this file’s copy. \
                Close it there and Kotton removes it.";
    for (state, menu, said) in [
        (OutsideState::Asking, &["Export…", "Delete"][..], &[][..]),
        (OutsideState::NotOpened, &OPENS, &[]),
        (
            OutsideState::Open,
            &DONE,
            &["a.txt is open externally *"][..],
        ),
        (
            OutsideState::Saving,
            &DONE,
            &["a.txt is open externally *"][..],
        ),
        (OutsideState::Closed, &OPENS, &[]),
        (OutsideState::NotRemoved, &OPENS, &[held]),
    ] {
        let (tree, mut screen) = notes();
        stand_outside(&tree, &mut screen, &[(A, state, None)]);
        assert_eq!(screen.stands_outside(A), Some(state));
        assert_eq!(screen.stands_outside("a.txt"), None, "another of that name");
        assert_eq!(offered(&screen), menu, "{state:?}");
        assert_eq!(lines(&screen), said, "{state:?}");
        assert!(told(&screen).is_empty(), "{state:?}");
    }
}

#[test]
fn a_click_asks_to_open_the_selected_file_and_then_says_done() {
    let (tree, mut screen) = notes();
    click(&tree, &mut screen, Does::CloseOutside);
    assert!(tree.outside_asks.borrow().is_empty(), "nothing is open");
    click(&tree, &mut screen, Does::OpenOutside);
    assert!(screen.stands_outside(A).is_none() && told(&screen).is_empty());
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    click(&tree, &mut screen, Does::OpenOutside);
    click(&tree, &mut screen, Does::CloseOutside);
    assert_eq!(
        *tree.outside_asks.borrow(),
        ["open Notes/a.txt", "done Notes/a.txt"]
    );
}

#[test]
fn a_folder_a_question_and_trash_offer_nothing_outside() {
    let (tree, mut screen) = notes();
    click(&tree, &mut screen, Does::Ask);
    click(&tree, &mut screen, Does::OpenOutside);
    click(&tree, &mut screen, Does::AskFolder);
    click(&tree, &mut screen, Does::OpenOutside);
    screen.go(&tree, &Go::Deleted);
    click(&tree, &mut screen, Does::OpenOutside);
    assert!(tree.outside_asks.borrow().is_empty());
}

#[test]
fn a_file_is_opened_outside_while_others_are_copied() {
    let (tree, mut screen) = notes();
    stands(&tree, &mut screen, BringingIn, TransferState::Running(2));
    click(&tree, &mut screen, Does::OpenOutside);
    assert_eq!(*tree.outside_asks.borrow(), ["open Notes/a.txt"]);
    let why = "This computer has no program that opens it.";
    let not_opened = [(A, OutsideState::NotOpened, Some(why))];
    stand_outside(&tree, &mut screen, &not_opened);
    assert_eq!(said(&screen), fine("Importing 2 files…"));
    assert_eq!(told(&screen), [("a.txt", why)]);
}

#[test]
fn why_a_file_was_not_opened_is_said_once_for_each_ask() {
    let (tree, mut screen) = notes();
    let why = "Kotton does not open this kind of file in another program. Export it instead.";
    let not_opened = [(A, OutsideState::NotOpened, Some(why))];
    for _ in 0..2 {
        click(&tree, &mut screen, Does::OpenOutside);
        assert!(told(&screen).is_empty(), "not what the ask before came to");
        stand_outside(&tree, &mut screen, &not_opened);
        assert_eq!(told(&screen), [("a.txt", why)]);
        // To turn to the window is no click elsewhere, and a frame of another file repeats nothing.
        screen.look(&tree, false);
        screen.told_outside(&tree);
        assert_eq!(told(&screen).len(), 1);
        screen.press(&tree, A);
        screen.look(&tree, false);
        screen.told_outside(&tree);
        screen.told(&tree);
        assert!(told(&screen).is_empty(), "once");
    }
}

#[test]
fn a_save_that_did_not_come_back_is_said() {
    let (tree, mut screen) = notes();
    let why = "A save could not be brought back.";
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, Some(why))]);
    assert_eq!(told(&screen), [("a.txt", why)]);
    assert_eq!(
        lines(&screen),
        [format!("a.txt {why} *")],
        "it is still open"
    );
}

#[test]
fn an_ask_to_open_or_close_that_is_refused_says_why_in_files_words() {
    for (does, answer, why) in [
        (
            Does::OpenOutside,
            "over the limit: an app may have 8 files open outside at once",
            "Eight files are open externally. Choose Done editing on one first.",
        ),
        (
            Does::OpenOutside,
            "Kotton does not open this kind of file in another program",
            "Kotton can’t open this kind of file externally. Export it instead.",
        ),
        (
            Does::OpenOutside,
            "permission denied: 'Your files' is read-only",
            "Files is not allowed to open this externally.",
        ),
        (
            Does::OpenOutside,
            "files.open-outside 'Notes/a.txt': the host could not do this",
            "This file couldn’t be opened externally.",
        ),
        (
            Does::CloseOutside,
            "not open outside",
            "This file is no longer open externally.",
        ),
        (
            Does::CloseOutside,
            "files.close-outside 'Notes/a.txt': the host could not do this",
            "Kotton could not finish with this file. Choose Done editing again.",
        ),
    ] {
        let (tree, mut screen) = notes();
        if does == Does::CloseOutside {
            stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
        }
        tree.unasked.set(Some(answer));
        click(&tree, &mut screen, does);
        assert_eq!(told(&screen), [("a.txt", why)]);
        screen.press(&tree, A);
        assert!(told(&screen).is_empty(), "until the next click");
    }
}

/// What is told of files opened outside that is no problem.
fn news(screen: &Screen) -> Vec<(&str, &str)> {
    let lines = screen.told_of_outside().iter();
    lines
        .inspect(|line| assert!(!line.problem))
        .map(|line| (line.says.as_str(), line.more.as_str()))
        .collect()
}

#[test]
fn the_first_save_says_that_the_version_from_before_is_in_trash() {
    let (tree, mut screen) = notes();
    let saved = |screen: &mut Screen, saves, kept_before| {
        tree.outside.borrow_mut()[0].saves = saves;
        tree.outside.borrow_mut()[0].kept_before = kept_before;
        screen.told_outside(&tree);
    };
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    saved(&mut screen, 1, false);
    assert!(news(&screen).is_empty(), "Kotton does not say that it is");
    saved(&mut screen, 2, true);
    let words = "Saved. The earlier version is in Trash.";
    assert_eq!(news(&screen), [("a.txt", words)]);
    screen.press(&tree, A);
    saved(&mut screen, 3, true);
    assert!(news(&screen).is_empty(), "once");
}

#[test]
fn the_end_says_once_that_later_saves_do_not_come_back() {
    let words = "Later saves in the other program won’t come back.";
    for over in [OutsideState::Closed, OutsideState::NotRemoved] {
        let (tree, mut screen) = notes();
        stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
        click(&tree, &mut screen, Does::CloseOutside);
        assert!(news(&screen).is_empty(), "it is not over yet");
        stand_outside(&tree, &mut screen, &[(A, over, None)]);
        assert_eq!(news(&screen), [("a.txt", words)]);
        screen.press(&tree, A);
        // A copy that was still held is removed.
        stand_outside(&tree, &mut screen, &[(A, OutsideState::Closed, None)]);
        assert!(news(&screen).is_empty(), "once");
    }
}

#[test]
fn the_folder_and_trash_are_listed_again_when_a_file_is_closed() {
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    tree.paths.borrow_mut().push("Notes/a (2).txt".to_owned());
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Closed, None)]);
    assert_eq!(names(&screen.window), ["a (2).txt", "a.txt"]);

    screen.go(&tree, &Go::Deleted);
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    let kept = ("before".to_owned(), A.to_owned());
    tree.kept.borrow_mut().push(kept);
    // Also where a click that has just listed Trash is what finds it closed.
    tree.outside.borrow_mut()[0].state = OutsideState::Closed;
    assert!(screen.look(&tree, true));
    assert_eq!(places(screen.deleted.as_ref().unwrap()), [A]);
}

#[test]
fn a_file_open_when_files_starts_is_marked() {
    let tree = tree(&["a.txt"]);
    let mut screen = started(&tree);
    tree.outside.borrow_mut().push(Standing {
        at: at("a.txt"),
        state: OutsideState::Open,
        saves: 1,
        kept_before: false,
        beside: None,
        trouble: None,
    });
    screen.look(&tree, true);
    assert_eq!(screen.stands_outside("a.txt"), Some(OutsideState::Open));
}

#[test]
fn while_kotton_asks_there_is_nothing_to_be_done_with() {
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Asking, None)]);
    for does in [Does::OpenOutside, Does::CloseOutside] {
        click(&tree, &mut screen, does);
    }
    assert!(tree.outside_asks.borrow().is_empty());
}

#[test]
fn an_edit_kept_under_another_name_is_said_once() {
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    // The name alone or its path: the last part is said.
    for beside in ["a (2).txt", "Notes/a (3).txt"] {
        tree.outside.borrow_mut()[0].beside = Some(beside.to_owned());
        screen.told_outside(&tree);
        let [line] = screen.told_of_outside() else {
            panic!("{:?}", screen.told_of_outside());
        };
        let saved = words::last(beside);
        let says = format!("“a.txt” changed here too. Your edit is saved as “{saved}”.");
        assert_eq!((&line.says, line.more.as_str()), (&says, ""));
        assert!(!line.problem);

        // A later save goes to the same name, and closing it changes nothing of that.
        screen.press(&tree, A);
        tree.outside.borrow_mut()[0].saves += 1;
        screen.told_outside(&tree);
        assert!(screen.told_of_outside().is_empty());
    }
    tree.outside.borrow_mut()[0].state = OutsideState::Closed;
    screen.told_outside(&tree);
    assert_eq!(
        news(&screen),
        [("a.txt", words::DONE)],
        "not the name again"
    );
}

/// The menu of a row, and the labels that a line sets apart from what is above them.
fn menu(screen: &mut Screen, row: &str) -> (Vec<&'static str>, Vec<&'static str>) {
    screen.menu(row, 100.0);
    assert_eq!(screen.menu_of(row), Some(100.0));
    let items = screen.offers();
    let apart: Vec<_> = items.iter().filter(|item| item.apart).copied().collect();
    (says(&items), says(&apart))
}

#[test]
fn each_row_has_the_menu_of_what_it_is() {
    let (tree, mut screen) = notes();
    let delete = vec!["Delete"];
    assert_eq!(menu(&mut screen, A), (OPENS.to_vec(), delete.clone()));
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    assert_eq!(menu(&mut screen, A), (DONE.to_vec(), delete.clone()));
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Asking, None)]);
    let asking = vec!["Export…", "Delete"];
    assert_eq!(menu(&mut screen, A), (asking, delete.clone()));
    stands(&tree, &mut screen, BringingIn, TransferState::Running(1));
    assert_eq!(menu(&mut screen, A), (delete.clone(), vec![]));

    screen.go(&tree, &Go::Folder(String::new()));
    assert_eq!(menu(&mut screen, "Notes"), (delete.clone(), vec![]));
    tree.keep(A);
    screen.go(&tree, &Go::Deleted);
    let trash = vec!["Put back", "Delete"];
    assert_eq!(menu(&mut screen, ID0), (trash, delete));
}

#[test]
fn a_menu_selects_its_file_and_one_is_up_at_a_time() {
    let tree = tree(&["a.txt", "b.txt", "Notes/"]);
    let mut screen = started(&tree);
    let chosen = |screen: &Screen| {
        let chosen = screen.window.chosen();
        chosen.map(|(entry, _)| entry.path.clone())
    };
    menu(&mut screen, "a.txt");
    menu(&mut screen, "b.txt");
    assert_eq!(screen.menu_of("a.txt"), None);
    assert_eq!(chosen(&screen).as_deref(), Some("b.txt"));

    // A click elsewhere and Escape take it away and do no more.
    screen.close();
    assert_eq!(screen.up(), None);
    assert_eq!(chosen(&screen).as_deref(), Some("b.txt"));
    menu(&mut screen, "Notes");
    assert!(screen.escape());
    assert_eq!((screen.up(), chosen(&screen)), (None, None));
    assert_eq!(screen.window.folder(), "", "a folder is not opened by it");
    assert!(!screen.escape(), "there is nothing to take away");

    // A row that leaves takes its menu with it, and one that was never there has none.
    menu(&mut screen, "a.txt");
    tree.paths.borrow_mut().retain(|p| p != "a.txt");
    screen.look(&tree, false);
    assert_eq!(screen.up(), None);
    screen.menu("a.txt", 0.0);
    assert_eq!(screen.up(), None);
}

#[test]
fn an_item_of_a_menu_acts_on_its_row_and_takes_the_menu_away() {
    let tree = tree(&["a.txt", "Notes/", "Notes/b.txt", "Notes/c.txt"]);
    let mut screen = started(&tree);
    let start = Instant::now();
    let later = || start + Duration::from_secs(1);
    screen.go(&tree, &Go::Folder(String::new()));
    menu(&mut screen, "a.txt");
    click(&tree, &mut screen, Does::Export);
    assert_eq!(*tree.transfers.borrow(), ["out [\"a.txt\"]"]);
    assert_eq!(screen.up(), None);

    menu(&mut screen, "Notes");
    screen.act(&tree, Does::Ask, || start);
    let question = screen.question().unwrap();
    assert_eq!(question.asks, "Delete “Notes”?");
    assert_eq!(question.says, "Its files stay in Trash for 30 days.");
    assert!(screen.escape() && !asked(&screen), "Escape says no");
    screen.act(&tree, Does::Delete, later);
    assert!(tree.kept.borrow().is_empty());

    menu(&mut screen, "Notes");
    screen.act(&tree, Does::Ask, || start);
    screen.act(&tree, Does::Delete, later);
    assert_eq!(names(&screen.window), ["a.txt"]);
    assert_eq!(screen.window.folder(), "");
    assert_eq!(tree.kept.borrow().len(), 2);

    screen.go(&tree, &Go::Deleted);
    menu(&mut screen, ID0);
    screen.act(&tree, Does::Ask, || start);
    let question = screen.question().unwrap();
    assert!(question.asks.ends_with(" now?"));
    assert_eq!(question.says, "This can’t be undone.");
    assert!(screen.escape() && !asked(&screen));
    menu(&mut screen, ID0);
    click(&tree, &mut screen, Does::PutBack);
    assert_eq!(tree.kept.borrow().len(), 1);
}

#[test]
fn a_menu_that_does_not_fit_under_its_row_goes_over_it() {
    // The kit does not lend these, so the sum is held to what the kit's sheet says.
    let look = look::css();
    for length in [
        "row-height:44px",
        "hair:1px",
        "gap-small:4px",
        "gap:8px",
        "gap-wide:12px",
    ] {
        assert!(look.contains(&format!("--{length};")), "{length}");
    }
    // Three items and a line are 115 tall, and end 8 above the end of a window at the least.
    assert_eq!(
        tokens::menu_top(300.4, 3, 1, 0),
        "top:calc(40px + clamp(-151px, (100vh - 463px) * 9999, 0px))"
    );
    // Above one strip, and above two.
    assert!(style::css().contains("--strip-height:40px;"));
    for (strips, end) in [(1, "100vh - 503px"), (2, "100vh - 543px")] {
        assert!(tokens::menu_top(300.4, 3, 1, strips).contains(end));
    }
    let (tree, mut screen) = notes();
    let strips = |screen: &Screen| screen.foot().strips();
    assert_eq!(strips(&screen), 0);
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    assert_eq!(strips(&screen), 1);
    let both = [A, B].map(|path| (path, OutsideState::Open, None));
    stand_outside(&tree, &mut screen, &both);
    assert_eq!(strips(&screen), 1, "the count of them");
    stands(&tree, &mut screen, BringingIn, TransferState::Running(1));
    assert_eq!(strips(&screen), 2);
}

const B: &str = "Notes/b.txt";

#[test]
fn one_file_open_is_named_and_two_are_counted_and_listed() {
    let (tree, mut screen) = notes();
    assert_eq!(screen.foot(), Default::default(), "nothing is there");
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    assert_eq!(lines(&screen), ["a.txt is open externally *"]);
    // Wherever the person is.
    screen.go(&tree, &Go::Deleted);
    assert_eq!(lines(&screen), ["a.txt is open externally *"]);
    screen.done(&tree, &at(A));
    assert_eq!(*tree.outside_asks.borrow(), ["done Notes/a.txt"]);

    let both = [(B, OutsideState::Open, None), (A, OutsideState::Open, None)];
    stand_outside(&tree, &mut screen, &both);
    let foot = screen.foot();
    assert!(foot.lines.is_empty());
    assert_eq!(foot.open, [at(A), at(B)]);
    assert_eq!(
        words::open_count(foot.open.len()),
        "2 files open externally"
    );
    screen.show_open();
    assert_eq!(screen.up(), Some(&Up::Open));
    assert!(screen.escape());
    screen.show_open();
    screen.done(&tree, &at(B));
    assert_eq!(
        tree.outside_asks.borrow().last().unwrap(),
        "done Notes/b.txt"
    );
    assert_eq!(screen.up(), None);

    // With one left there is no list.
    screen.show_open();
    let one = [(B, OutsideState::Closed, None), both[1]];
    stand_outside(&tree, &mut screen, &one);
    assert_eq!(screen.up(), None);
    assert!(screen.foot().open.is_empty());
}

#[test]
fn what_is_said_of_the_open_file_stands_in_place_of_its_line() {
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    tree.outside.borrow_mut()[0].kept_before = true;
    screen.told_outside(&tree);
    let saved = "a.txt Saved. The earlier version is in Trash. *";
    assert_eq!(lines(&screen), [saved]);
    screen.press(&tree, A);
    assert_eq!(lines(&screen), ["a.txt is open externally *"]);

    // What is said of anything else is beside it.
    stands(&tree, &mut screen, BringingIn, TransferState::Running(2));
    assert_eq!(
        lines(&screen),
        ["Importing 2 files…", "a.txt is open externally *"]
    );
}

#[test]
fn why_a_file_is_still_there_is_said_until_another_is_selected() {
    let (tree, mut screen) = notes();
    let start = Instant::now();
    screen.act(&tree, Does::Ask, || start);
    tree.broken.set(Some("the host could not do this"));
    screen.act(&tree, Does::Delete, || start + Duration::from_secs(1));
    let why = "a.txt This file could not be deleted.";
    assert_eq!(lines(&screen), [why]);
    tree.broken.set(None);
    screen.look(&tree, false);
    assert_eq!(lines(&screen), [why]);
    screen.press(&tree, A);
    assert!(lines(&screen).is_empty());

    tree.paths.borrow_mut().retain(|p| p != A);
    screen.look(&tree, false);
    assert_eq!(lines(&screen), ["a.txt This file is no longer here."]);
}

/// Ask whether to delete what is selected, or the open folder, and say yes in time.
fn say_yes(tree: &Tree, screen: &mut Screen, asks: Does) {
    let start = Instant::now();
    screen.act(tree, asks, || start);
    screen.act(tree, Does::Delete, || start + Duration::from_secs(1));
}

#[test]
fn deleting_an_open_file_ends_it_first() {
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    click(&tree, &mut screen, Does::Ask);
    let says = "It’s open externally. Later saves won’t come back.";
    assert_eq!(screen.question().unwrap().says, says);
    say_yes(&tree, &mut screen, Does::Ask);
    assert!(!asked(&screen));
    assert_eq!(*tree.outside_asks.borrow(), ["done Notes/a.txt"]);
    // Its last save is on its way back, whatever the person does meanwhile.
    screen.go(&tree, &Go::Folder(String::new()));
    screen.look(&tree, false);
    screen.told_outside(&tree);
    assert!(tree.kept.borrow().is_empty());

    stand_outside(&tree, &mut screen, &[(A, OutsideState::Closed, None)]);
    assert_eq!(tree.kept.borrow().len(), 1);
    assert_eq!(tree.outside_asks.borrow().len(), 1, "asked once");
    assert!(lines(&screen).is_empty(), "the question has said it");
    screen.told_outside(&tree);
    assert_eq!(tree.kept.borrow().len(), 1);
}

#[test]
fn the_row_of_an_open_file_leaves_once_it_is_deleted() {
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
    say_yes(&tree, &mut screen, Does::Ask);
    assert_eq!(names(&screen.window), ["a.txt"]);
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Closed, None)]);
    assert_eq!(screen.window.body(), Body::Empty);
    assert_eq!(screen.window.chosen(), None);
}

#[test]
fn deleting_a_folder_ends_each_open_file_in_it_first() {
    let tree = tree(&[
        "Notes/",
        "Notes/a.txt",
        "Notes/In/",
        "Notes/In/b.txt",
        "Notes.txt",
    ]);
    let mut screen = started(&tree);
    let (inner, other) = ("Notes/In/b.txt", "Notes.txt");
    let stand = |screen: &mut Screen, first, second| {
        let all = [
            (A, first, None),
            (inner, second, None),
            (other, OutsideState::Open, None),
        ];
        stand_outside(&tree, screen, &all);
    };
    stand(&mut screen, OutsideState::Open, OutsideState::Open);
    menu(&mut screen, "Notes");
    let start = Instant::now();
    screen.act(&tree, Does::Ask, || start);
    let says = "A file in it is open externally. Later saves won’t come back.";
    assert_eq!(screen.question().unwrap().says, says);
    screen.act(&tree, Does::Delete, || start + Duration::from_secs(1));
    let asked = ["done Notes/a.txt", "done Notes/In/b.txt"];
    assert_eq!(*tree.outside_asks.borrow(), asked, "not the one beside it");

    stand(&mut screen, OutsideState::Closed, OutsideState::Open);
    assert!(tree.kept.borrow().is_empty(), "one is still open");
    stand(&mut screen, OutsideState::Closed, OutsideState::Closed);
    assert_eq!(tree.kept.borrow().len(), 2);
    assert_eq!(names(&screen.window), ["Notes.txt"]);
    assert_eq!(*tree.outside_asks.borrow(), asked);
}

const NOT_ENDED: &str = "Kotton could not finish with this file, so nothing was deleted.";

/// The file is ended so that it can be deleted, and comes to stand so.
fn ends_as(before: Option<&str>, after: &[(OutsideState, Option<&str>, Option<&str>)]) {
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, before)]);
    say_yes(&tree, &mut screen, Does::Ask);
    screen.look(&tree, false);
    assert!(screen.told_of_outside().is_empty(), "it waits");
    let all: Vec<_> = after
        .iter()
        .map(|(state, why, _)| (A, *state, *why))
        .collect();
    *tree.outside.borrow_mut() = Vec::new();
    stand_outside_quietly(&tree, &all);
    for (file, (.., beside)) in tree.outside.borrow_mut().iter_mut().zip(after) {
        file.beside = beside.map(str::to_owned);
    }
    screen.told_outside(&tree);
    let line = screen.told_of_outside().last().unwrap();
    assert_eq!(
        (line.says.as_str(), line.more.as_str()),
        ("a.txt", NOT_ENDED)
    );
    if after.iter().any(|(.., beside)| beside.is_some()) {
        let kept = "“a.txt” changed here too. Your edit is saved as “a (2).txt”.";
        assert!(screen.told_of_outside().iter().any(|l| l.says == kept));
    }
    assert!(tree.kept.borrow().is_empty());

    // Closed later, it is not deleted for having been asked about.
    screen.done(&tree, &at(A));
    stand_outside(&tree, &mut screen, &[(A, OutsideState::Closed, None)]);
    screen.look(&tree, false);
    assert!(tree.kept.borrow().is_empty());
    // The person can say so again.
    say_yes(&tree, &mut screen, Does::Ask);
    assert_eq!(tree.kept.borrow().len(), 1);
}

#[test]
fn a_file_that_does_not_end_as_it_should_is_not_deleted() {
    use OutsideState::{Asking, Closed, NotRemoved, Open};
    let lost = Some("A save could not be brought back.");
    let held = Some("A program is using the copy.");
    let beside = Some("a (2).txt");
    ends_as(None, &[(Open, lost, None)]);
    ends_as(None, &[(Closed, lost, None)]);
    ends_as(None, &[(NotRemoved, held, None)]);
    ends_as(None, &[(NotRemoved, None, None)]);
    ends_as(None, &[(Closed, None, beside)]);
    ends_as(None, &[(Open, None, beside)]);
    ends_as(None, &[(Asking, None, None)]);
    ends_as(None, &[]);
    // A save was lost before the person said yes, and nothing says that it came back since.
    ends_as(lost, &[(Closed, lost, None)]);
    ends_as(lost, &[(Open, held, None)]);
}

#[test]
fn a_file_with_a_save_coming_in_is_an_open_one() {
    use OutsideState::{Closed, Open, Saving};
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, Saving, None)]);
    let asks = calls(&tree, || _ = screen.after_click(&tree));
    assert_eq!(asks, ["outside"], "open before Files started");
    click(&tree, &mut screen, Does::Ask);
    let says = "It’s open externally. Later saves won’t come back.";
    assert_eq!(screen.question().unwrap().says, says);
    // It is ended first, and the delete waits while the save comes in and after.
    say_yes(&tree, &mut screen, Does::Ask);
    assert_eq!(*tree.outside_asks.borrow(), ["done Notes/a.txt"]);
    for state in [Saving, Open, Saving] {
        stand_outside(&tree, &mut screen, &[(A, state, None)]);
        assert!(tree.kept.borrow().is_empty() && told(&screen).is_empty());
    }
    stand_outside(&tree, &mut screen, &[(A, Closed, None)]);
    assert_eq!(tree.kept.borrow().len(), 1);

    // One opened since the person said yes is not deleted with its folder.
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, Open, None)]);
    say_yes(&tree, &mut screen, Does::AskFolder);
    stand_outside(&tree, &mut screen, &[(A, Closed, None), (B, Saving, None)]);
    assert!(tree.kept.borrow().is_empty());
    assert_eq!(told(&screen).len(), 1);

    // Its end is said, and it is counted with the others that are open.
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, Saving, None), (B, Open, None)]);
    assert_eq!(screen.foot().open, [at(A), at(B)]);
    stand_outside(&tree, &mut screen, &[(A, Closed, None)]);
    assert_eq!(news(&screen), [("a.txt", words::DONE)]);
}

#[test]
fn a_file_whose_end_is_refused_is_not_deleted() {
    for answer in ["the host could not do this", "not open outside"] {
        let (tree, mut screen) = notes();
        stand_outside(&tree, &mut screen, &[(A, OutsideState::Open, None)]);
        tree.unasked.set(Some(answer));
        say_yes(&tree, &mut screen, Does::Ask);
        assert!(!asked(&screen));
        assert_eq!(lines(&screen), [format!("a.txt {NOT_ENDED} *")]);
        stand_outside(&tree, &mut screen, &[(A, OutsideState::Closed, None)]);
        assert!(tree.kept.borrow().is_empty());
    }
}

#[test]
fn a_folder_with_one_file_that_does_not_end_is_not_deleted() {
    use OutsideState::{Closed, Open};
    let tree = tree(&["Notes/", A, B]);
    let mut screen = started(&tree);
    screen.go(&tree, &Go::Folder("Notes".to_owned()));
    stand_outside(&tree, &mut screen, &[(A, Open, None), (B, Open, None)]);
    say_yes(&tree, &mut screen, Does::AskFolder);
    assert_eq!(tree.outside_asks.borrow().len(), 2);
    stand_outside(&tree, &mut screen, &[(A, Closed, None), (B, Open, None)]);
    let lost = Some("A save could not be brought back.");
    stand_outside(&tree, &mut screen, &[(A, Closed, None), (B, Closed, lost)]);
    let why = "Kotton could not finish with a file in this folder, so nothing was deleted.";
    assert_eq!(told(&screen).last(), Some(&("Notes", why)));
    stand_outside(&tree, &mut screen, &[(A, Closed, None), (B, Closed, None)]);
    assert!(tree.kept.borrow().is_empty());
}

#[test]
fn a_folder_in_which_a_file_was_opened_since_is_not_deleted() {
    use OutsideState::{Closed, Open};
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, Open, None)]);
    say_yes(&tree, &mut screen, Does::AskFolder);
    stand_outside(&tree, &mut screen, &[(A, Closed, None), (B, Open, None)]);
    assert!(tree.kept.borrow().is_empty());
    assert_eq!(told(&screen).len(), 1);
}

#[test]
fn one_delete_waits_at_a_time() {
    use OutsideState::{Closed, Open};
    let (tree, mut screen) = notes();
    stand_outside(&tree, &mut screen, &[(A, Open, None)]);
    say_yes(&tree, &mut screen, Does::Ask);
    screen.act(&tree, Does::AskFolder, Instant::now);
    assert!(!asked(&screen));
    assert_eq!(told(&screen), [("Notes", "Finish the first delete.")]);
    stand_outside(&tree, &mut screen, &[(A, Closed, None)]);
    assert_eq!(tree.kept.borrow().len(), 1);
    click(&tree, &mut screen, Does::AskFolder);
    assert!(asked(&screen), "it is over");
}

#[test]
fn a_question_about_a_folder_closes_when_its_row_goes() {
    let tree = tree(&["Notes/", "a.txt"]);
    let mut screen = started(&tree);
    menu(&mut screen, "Notes");
    click(&tree, &mut screen, Does::Ask);
    assert!(asked(&screen));
    tree.paths.borrow_mut().retain(|p| p != "Notes/");
    assert!(screen.look(&tree, false));
    assert!(!asked(&screen));
    assert_eq!(screen.window.chosen(), None);
}

#[test]
fn a_long_name_keeps_its_ending() {
    let long = "letter to the landlord about the kitchen window.docx";
    let halves = words::halves(long, words::ENDING).unwrap();
    assert_eq!(
        halves,
        ("letter to the landlord about the kitchen w", "indow.docx")
    );
    assert_eq!(words::halves("Letter to Zoe.docx", words::ENDING), None);
    assert_eq!(words::halves("", words::ENDING), None);
    let short = words::halves("Letter to Zoe.docx", words::SHORT_ENDING);
    assert_eq!(short, Some(("Letter to Zoe", ".docx")));
    // The limit is of characters, not bytes.
    let (start, ending) = words::halves(
        "写真写真写真写真写真写真写真写真写真写真.jpg",
        words::ENDING,
    )
    .unwrap();
    assert_eq!((start.chars().count(), ending), (14, "写真写真写真.jpg"));
    // Nor of the parts of one: an accent stays on its letter, and joined emoji stay joined.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    for (start, ending) in [
        ("Vacation caf", "e\u{301}.txt".to_owned()),
        ("Trip with ", format!("{family}.jpg")),
    ] {
        let name = format!("{start}{ending}");
        let halves = words::halves(&name, words::SHORT_ENDING);
        assert_eq!(halves, Some((start, ending.as_str())));
    }
}

#[test]
fn while_kotton_asks_about_a_file_it_is_not_deleted_and_nor_is_its_folder() {
    let why = "Answer Kotton’s question first.";
    for asks in [Does::Ask, Does::AskFolder] {
        let (tree, mut screen) = notes();
        stand_outside(&tree, &mut screen, &[(A, OutsideState::Asking, None)]);
        screen.act(&tree, asks, Instant::now);
        assert!(!asked(&screen), "{asks:?}");
        assert_eq!(told(&screen), [("a.txt", why)]);
        say_yes(&tree, &mut screen, asks);
        assert!(tree.kept.borrow().is_empty(), "{asks:?}");

        // Kotton begins to ask while the question is up.
        let (tree, mut screen) = notes();
        let start = Instant::now();
        screen.act(&tree, asks, || start);
        stand_outside(&tree, &mut screen, &[(A, OutsideState::Asking, None)]);
        screen.act(&tree, Does::Delete, || start + Duration::from_secs(1));
        assert!(!asked(&screen), "{asks:?}");
        assert_eq!(told(&screen), [("a.txt", why)]);
        assert!(tree.kept.borrow().is_empty());
        assert!(
            tree.outside_asks.borrow().is_empty(),
            "nothing is withdrawn"
        );
    }
}

#[test]
fn a_file_cut_short_is_said_once_at_the_start() {
    for (cut_short, said) in [
        (true, vec![words::CUT_SHORT.to_owned()]),
        (false, Vec::new()),
    ] {
        let tree = tree(&["a.txt"]);
        tree.cut_short.set(cut_short);
        let mut screen = started(&tree);
        assert_eq!(screen.hear_cut_short(&tree), cut_short);
        assert_eq!(lines(&screen), said);
        // Turning to the window leaves the line, and the next click takes it away for good.
        screen.look(&tree, false);
        screen.told_outside(&tree);
        assert_eq!(lines(&screen), said);
        screen.press(&tree, "a.txt");
        screen.look(&tree, false);
        screen.told_outside(&tree);
        assert!(lines(&screen).is_empty());
        assert_eq!(tree.cut_short_asks.get(), 1);
    }
}

/// What the store was asked while that was done, in order.
fn calls(tree: &Tree, does: impl FnOnce()) -> Vec<&'static str> {
    tree.calls.take();
    does();
    tree.calls.take()
}

#[test]
fn each_action_reads_only_what_it_changes() {
    let tree = tree(&["Notes/", A, B, "Notes/In/", "c.txt"]);
    let mut screen = started(&tree);
    let s = &mut screen;
    let top = Go::Folder(String::new());
    let (start, later) = (Instant::now(), Instant::now() + Duration::from_secs(1));
    s.go(&tree, &top);
    s.look(&tree, true);

    let list = ["list"];
    assert_eq!(calls(&tree, || s.click(&tree, "Notes", || start)), list);
    assert_eq!(calls(&tree, || s.go(&tree, &top)), list);
    assert_eq!(calls(&tree, || s.go(&tree, &Go::Deleted)), ["deleted"]);
    s.go(&tree, &Go::Folder("Notes".to_owned()));

    let nothing = calls(&tree, || {
        s.click(&tree, A, || start);
        s.menu(A, 0.0);
        s.close();
        s.menu(A, 0.0);
        assert!(s.escape());
        s.act(&tree, Does::Ask, || start);
        s.act(&tree, Does::Cancel, || start);
        s.act(&tree, Does::AskFolder, || start);
        assert!(s.escape());
        s.menu(A, 0.0);
        s.act(&tree, Does::Ask, || start);
    });
    assert!(nothing.is_empty(), "{nothing:?}");
    let mut act = |does| calls(&tree, || s.act(&tree, does, || later));
    assert_eq!(act(Does::Delete), ["delete"]);
    // One transfer is at a time, so how it stands is read first.
    assert_eq!(act(Does::Import), ["transfer", "import_into"]);
    assert_eq!(names(&s.window), ["In", "b.txt"]);

    s.press(&tree, B);
    let mut act = |does| calls(&tree, || s.act(&tree, does, || later));
    assert_eq!(act(Does::Export), ["transfer", "export_copy"]);
    assert_eq!(act(Does::OpenOutside), ["open_outside"]);
    // The folder above it opens.
    s.act(&tree, Does::AskFolder, || start);
    let delete = calls(&tree, || s.act(&tree, Does::Delete, || later));
    assert_eq!(delete, ["delete_folder", "list"]);

    s.go(&tree, &Go::Deleted);
    let id = s.deleted.as_ref().unwrap().rows()[0].row();
    s.click(&tree, &id, || start);
    let mut act = |does| calls(&tree, || s.act(&tree, does, || later));
    assert_eq!(act(Does::PutBack), ["put_back"]);
}

#[test]
fn a_word_from_kotton_reads_how_that_stands_and_the_list_where_files_changed() {
    let (tree, mut screen) = notes();
    let mut outside = |state, saves| {
        stand_outside_quietly(&tree, &[(A, state, None)]);
        tree.outside.borrow_mut()[0].saves = saves;
        calls(&tree, || _ = screen.told_outside(&tree))
    };
    assert_eq!(outside(OutsideState::Asking, 0), ["outside"]);
    assert_eq!(outside(OutsideState::Open, 0), ["outside"]);
    // That a save comes in changes no file yet.
    assert_eq!(outside(OutsideState::Saving, 0), ["outside"]);
    assert_eq!(outside(OutsideState::Open, 1), ["outside", "list"]);
    assert_eq!(outside(OutsideState::Open, 1), ["outside"]);
    assert_eq!(outside(OutsideState::Closed, 1), ["outside", "list"]);
    assert_eq!(screen.stands_outside(A), Some(OutsideState::Closed));

    let mut transfer = |direction, state| {
        *tree.transfer.borrow_mut() = Some(Transfer { direction, state });
        calls(&tree, || _ = screen.told(&tree))
    };
    let over = || TransferState::Over(ended(1, &[]));
    for state in [TransferState::Running(1), over()] {
        assert_eq!(transfer(SavingOut, state), ["transfer"]);
    }
    assert_eq!(transfer(BringingIn, TransferState::Choosing), ["transfer"]);
    let nothing = TransferState::Over(ended(0, &[]));
    assert_eq!(transfer(BringingIn, nothing), ["transfer"]);
    transfer(BringingIn, TransferState::Choosing);
    assert_eq!(transfer(BringingIn, over()), ["transfer", "list"]);
}

#[test]
fn a_double_click_on_a_file_asks_once_to_open_it() {
    let (tree, mut screen) = notes();
    let start = Instant::now();
    let asks = || tree.outside_asks.borrow().len();
    let mut click = |row, ms| screen.click(&tree, row, || start + Duration::from_millis(ms));
    let twice = TWICE.as_millis() as u64;
    click(A, 0);
    click(A, twice);
    assert_eq!(asks(), 0, "two clicks");
    // The second of those is the first of these.
    click(A, 2 * twice - 1);
    assert_eq!(*tree.outside_asks.borrow(), ["open Notes/a.txt"]);
    for ms in 1..5 {
        click(A, 2 * twice + ms);
    }
    assert_eq!(asks(), 1, "Kotton has yet to answer");

    for state in [
        OutsideState::Asking,
        OutsideState::Open,
        OutsideState::Saving,
    ] {
        stand_outside(&tree, &mut screen, &[(A, state, None)]);
        for ms in 0..2 {
            screen.click(&tree, A, || {
                start + Duration::from_secs(9) + 100 * TWICE * ms
            });
            screen.click(&tree, A, || {
                start + Duration::from_secs(9) + 100 * TWICE * ms
            });
        }
        assert_eq!(asks(), 1, "{state:?}");
    }
    assert!(told(&screen).is_empty());
}

#[test]
fn only_two_clicks_on_one_file_are_a_double_click() {
    let tree = tree(&["Notes/", A, B, "Notes/In/"]);
    let mut screen = started(&tree);
    let now = Instant::now();
    screen.go(&tree, &Go::Folder("Notes".to_owned()));
    screen.click(&tree, A, || now);
    screen.click(&tree, B, || now);
    screen.menu(B, 0.0);
    screen.close();
    screen.click(&tree, B, || now);
    assert!(tree.outside_asks.borrow().is_empty());

    tree.keep(A);
    screen.go(&tree, &Go::Deleted);
    screen.click(&tree, ID0, || now);
    screen.click(&tree, ID0, || now);
    assert!(tree.outside_asks.borrow().is_empty(), "not in Trash");

    screen.go(&tree, &Go::Folder("Notes".to_owned()));
    let refusal = "Kotton does not open this kind of file in another program";
    tree.unasked.set(Some(refusal));
    screen.click(&tree, B, || now);
    screen.click(&tree, B, || now);
    let why = "Kotton can’t open this kind of file externally. Export it instead.";
    assert_eq!(told(&screen), [("b.txt", why)]);
}

#[test]
fn only_a_kind_that_is_opened_externally_is_offered_for_it() {
    let tree = tree(&["a.docx", "script.bat"]);
    let mut screen = started(&tree);
    let delete = vec!["Delete"];
    assert_eq!(
        menu(&mut screen, "a.docx"),
        (OPENS.to_vec(), delete.clone())
    );
    let refused = vec!["Rename…", "Export…", "Delete"];
    assert_eq!(menu(&mut screen, "script.bat"), (refused, delete.clone()));
    stands(&tree, &mut screen, BringingIn, TransferState::Running(1));
    let running = vec!["Rename…", "Delete"];
    assert_eq!(menu(&mut screen, "script.bat"), (running, delete));
}

#[test]
fn a_double_click_on_a_kind_that_is_refused_says_so_without_asking_kotton() {
    let tree = tree(&["a.docx", "script.bat"]);
    let mut screen = started(&tree);
    let now = Instant::now();
    let made = calls(&tree, || {
        screen.click(&tree, "script.bat", || now);
        screen.click(&tree, "script.bat", || now);
    });
    assert!(made.is_empty(), "{made:?}");
    assert_eq!(told(&screen), [("script.bat", words::KIND_REFUSED)]);

    let made = calls(&tree, || {
        screen.click(&tree, "a.docx", || now);
    });
    assert!(made.is_empty(), "{made:?}");
    assert!(told(&screen).is_empty(), "until the next click");
    let made = calls(&tree, || {
        screen.click(&tree, "a.docx", || now);
    });
    assert_eq!(made, ["open_outside"]);
}

#[test]
fn a_kind_is_known_by_the_end_of_its_name_in_any_case() {
    for name in ["a.docx", "Notes/A.PDF", "b.tar.Txt"] {
        assert!(is_opened_outside(name), "{name}");
    }
    for name in ["script.bat", "a.doc", "pdf", ".pdf", "a.", "x.pdf/notes"] {
        assert!(!is_opened_outside(name), "{name}");
    }
}

#[test]
fn a_waiting_delete_is_dropped_when_a_file_of_it_is_opened_again() {
    use OutsideState::{Closed, Open};
    let refusal = Some("the host could not do this");
    for (file, answer, is_deleted) in [(B, None, false), (B, refusal, true), ("c.txt", None, true)]
    {
        let tree = tree(&["Notes/", A, B, "c.txt"]);
        let mut screen = started(&tree);
        screen.go(&tree, &Go::Folder("Notes".to_owned()));
        stand_outside(&tree, &mut screen, &[(A, Open, None)]);
        say_yes(&tree, &mut screen, Does::AskFolder);
        let (folder, _) = file.rsplit_once('/').unwrap_or_default();
        screen.go(&tree, &Go::Folder(folder.to_owned()));
        screen.press(&tree, file);
        tree.unasked.set(answer);
        screen.act(&tree, Does::OpenOutside, Instant::now);
        let is_said = |(_, why): &(&str, &str)| why.ends_with("so nothing was deleted.");
        assert_eq!(!told(&screen).iter().any(is_said), is_deleted);
        stand_outside(&tree, &mut screen, &[(A, Closed, None)]);
        assert_eq!(!tree.kept.borrow().is_empty(), is_deleted, "{file}");
    }
}

#[test]
fn trash_that_says_it_may_not_be_seen_loses_its_row() {
    let tree = tree(&["a.txt"]);
    let mut screen = started(&tree);
    assert_eq!(sidebar(&screen).len(), 2);
    tree.partial.set(true);
    screen.go(&tree, &Go::Deleted);
    assert!(screen.deleted.is_none());
    assert_eq!(sidebar(&screen), [row(HOME, true)]);
}

#[test]
fn whether_trash_is_there_is_asked_again_only_after_an_ask_that_failed() {
    let tree = tree(&["a.txt"]);
    tree.unlisted.set(Some("the host could not do this"));
    let mut screen = started(&tree);
    let top = Go::Folder(String::new());
    screen.go(&tree, &top);
    screen.look(&tree, true);
    assert_eq!(sidebar(&screen).len(), 1);
    tree.unlisted.set(None);
    assert_eq!(calls(&tree, || screen.go(&tree, &top)), ["deleted", "list"]);
    assert_eq!(sidebar(&screen).len(), 2);
    assert_eq!(calls(&tree, || screen.go(&tree, &top)), ["list"]);
}

#[test]
fn an_import_found_over_by_the_next_ask_is_listed() {
    let (tree, mut screen) = notes();
    stands(&tree, &mut screen, BringingIn, TransferState::Running(1));
    tree.paths.borrow_mut().push(B.to_owned());
    let state = TransferState::Over(ended(1, &[]));
    *tree.transfer.borrow_mut() = Some(Transfer {
        direction: BringingIn,
        state,
    });
    tree.unasked.set(Some("the host could not do this"));
    screen.act(&tree, Does::Import, Instant::now);
    assert_eq!(names(&screen.window), ["a.txt", "b.txt"]);
}

#[test]
fn a_file_opened_before_files_started_is_asked_about_at_each_click() {
    use OutsideState::{Closed, Open};
    let (tree, mut screen) = notes();
    assert!(calls(&tree, || _ = screen.after_click(&tree)).is_empty());
    // No word of it comes from Kotton to this start.
    stand_outside_quietly(&tree, &[(A, Open, None)]);
    screen.look(&tree, true);
    let click = |screen: &mut Screen| calls(&tree, || _ = screen.after_click(&tree));
    assert_eq!(click(&mut screen), ["outside"]);

    say_yes(&tree, &mut screen, Does::Ask);
    assert_eq!(click(&mut screen), ["outside"]);
    stand_outside_quietly(&tree, &[(A, Closed, None)]);
    assert_eq!(click(&mut screen), ["outside", "delete", "list"]);
    assert_eq!(screen.window.body(), Body::Empty);
    assert!(click(&mut screen).is_empty(), "nothing is open");

    // The same with Done editing.
    let (tree, mut screen) = notes();
    stand_outside_quietly(&tree, &[(A, Open, None)]);
    screen.look(&tree, true);
    screen.done(&tree, &at(A));
    stand_outside_quietly(&tree, &[(A, Closed, None)]);
    assert!(screen.after_click(&tree));
    assert_eq!(news(&screen), [("a.txt", words::DONE)]);
    assert!(screen.foot().open.is_empty());
}

#[test]
fn a_file_this_start_opened_is_asked_about_at_a_click_only_while_a_delete_waits() {
    use OutsideState::{Closed, Open};
    let (tree, mut screen) = notes();
    screen.act(&tree, Does::OpenOutside, Instant::now);
    stand_outside(&tree, &mut screen, &[(A, Open, None)]);
    assert!(calls(&tree, || _ = screen.after_click(&tree)).is_empty());
    say_yes(&tree, &mut screen, Does::Ask);
    stand_outside_quietly(&tree, &[(A, Closed, None)]);
    assert!(screen.after_click(&tree));
    assert_eq!(tree.kept.borrow().len(), 1);
}

#[test]
fn a_double_click_on_a_folder_opens_that_one_alone() {
    let tree = tree(&["Notes/", "Notes/In/", A]);
    let mut screen = started(&tree);
    let start = Instant::now();
    // Each listing takes two seconds.
    let lists = || tree.calls.borrow().iter().filter(|c| **c == "list").count() as u32;
    let clock = || start + Duration::from_secs(2) * lists();
    screen.click(&tree, "Notes", clock);
    for row in ["Notes/In", A] {
        screen.click(&tree, row, clock);
        assert_eq!(screen.window.folder(), "Notes");
        assert_eq!(screen.window.chosen(), None);
    }
    screen.click(&tree, "Notes/In", || clock() + TWICE);
    assert_eq!(screen.window.folder(), "Notes/In");
}
