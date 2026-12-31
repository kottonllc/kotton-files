// SPDX-License-Identifier: AGPL-3.0-or-later
//! The window as it is drawn, and what a click on it leads to.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use kotton_sdk::_generated::kotton::app::surface::{
    DomEvent, InputEvent, KeyEvent, ModifierFlags, PointerEvent, PointerKind,
};
use kotton_sdk::render::{
    commit_component, dispatch_dom_event, forget_surface, init_vdom, rerender, MutationBatch,
    SurfaceRef, SurfaceSink, WireAttrValue, WireMutation, WireTemplateAttr, WireTemplateNode,
};

use kotton_sdk::fs::OutsideState;
use kotton_sdk::look;

use crate::choices::{Does, WAIT};
use crate::drives::Dir;
use crate::screen::{Go, Screen, Up};
use crate::store::{
    Tree, ASKED_AFTER, CALLS, CUT_SHORT, DRAWS, HELD, NAMED, OUTSIDE, TAKES, WAITS,
};
use crate::view::{input, launch, mutate, state, Files};
use crate::{style, words};

/// Keeps what was drawn on it.
#[derive(Default)]
struct Sheet(RefCell<Vec<Vec<u8>>>);

impl SurfaceSink for Sheet {
    fn commit_patch(&self, patch: &[u8]) {
        DRAWS.set(DRAWS.get() + 1);
        self.0.borrow_mut().push(patch.to_vec());
    }
    fn ordinal(&self) -> u32 {
        0
    }
    fn close(&self) {}
    fn raise(&self) {}
    fn request_size(&self, _: u32, _: u32) {}
    fn set_title(&self, _: &str) {}
}

impl Sheet {
    /// What was drawn since this was last asked, as it was sent.
    fn drawn(&self) -> String {
        let patches = self.0.take();
        let texts = patches
            .iter()
            .map(|p| std::str::from_utf8(&p[1..]).unwrap());
        texts.collect()
    }

    /// The elements drawn last that listen for `event`, in the order they were made.
    fn hearing(&self, event: &str) -> Vec<u64> {
        let patches = self.0.borrow();
        let batch: MutationBatch = serde_json::from_slice(&patches.last().unwrap()[1..]).unwrap();
        let heard = batch.mutations.into_iter().filter_map(|m| match m {
            WireMutation::NewEventListener { id, name } if name == event => Some(id),
            _ => None,
        });
        heard.collect()
    }
}

/// An element or words of a first draw, where they are in the window.
#[derive(Default)]
struct Node {
    id: u64,
    /// Its class, or the words.
    says: String,
    children: Vec<Node>,
}

impl Node {
    fn of(template: &WireTemplateNode) -> Node {
        match template {
            WireTemplateNode::El {
                attrs, children, ..
            } => {
                let class = attrs.iter().find_map(|attr| match attr {
                    WireTemplateAttr::Static { name, value, .. } if name == "class" => Some(value),
                    _ => None,
                });
                Node {
                    says: class.cloned().unwrap_or_default(),
                    children: children.iter().map(Node::of).collect(),
                    ..Node::default()
                }
            }
            WireTemplateNode::Text { s } => Node {
                says: s.clone(),
                ..Node::default()
            },
            _ => Node::default(),
        }
    }

    fn at(&mut self, path: &[u8]) -> &mut Node {
        path.iter()
            .fold(self, |node, at| &mut node.children[*at as usize])
    }

    fn find(&mut self, id: u64) -> Option<&mut Node> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|child| child.find(id))
    }

    /// Each class and all words, from the top of the window.
    fn read(&self, into: &mut Vec<String>) {
        if !self.says.is_empty() {
            into.push(self.says.clone());
        }
        self.children.iter().for_each(|child| child.read(into));
    }
}

/// Each class and all words of a window drawn once, in the order they are in it. The patch names
/// them in the order they were made, which is another.
fn in_order(sheet: &Sheet) -> Vec<String> {
    let patches = sheet.0.borrow();
    let [patch] = &patches[..] else {
        panic!("{} draws", patches.len());
    };
    let batch: MutationBatch = serde_json::from_slice(&patch[1..]).unwrap();
    let mut stack: Vec<Node> = Vec::new();
    for mutation in batch.mutations {
        match mutation {
            WireMutation::LoadTemplate { tpl, index, id } => {
                let template = batch.templates.iter().find(|t| t.id == tpl).unwrap();
                let node = Node::of(&template.roots[index as usize]);
                stack.push(Node { id, ..node });
            }
            WireMutation::CreateTextNode { value: says, id } => stack.push(Node {
                id,
                says,
                ..Node::default()
            }),
            WireMutation::CreatePlaceholder { id } => stack.push(Node {
                id,
                ..Node::default()
            }),
            WireMutation::AssignNodeId { path, id } => {
                stack.last_mut().unwrap().at(&path).id = id;
            }
            WireMutation::ReplacePlaceholder { path, m } => {
                let nodes = stack.split_off(stack.len() - m as usize);
                let (at, parent) = path.split_last().unwrap();
                let parent = stack.last_mut().unwrap().at(parent);
                let at = *at as usize;
                parent.children.splice(at..=at, nodes);
            }
            WireMutation::SetAttribute {
                id,
                name,
                value: WireAttrValue::Text { v },
                ..
            } if name == "class" => {
                let node = stack.iter_mut().find_map(|node| node.find(id));
                node.unwrap().says = v;
            }
            WireMutation::SetAttribute { .. }
            | WireMutation::NewEventListener { .. }
            | WireMutation::AppendChildren { .. } => {}
            _ => panic!("not of a first draw"),
        }
    }
    let mut read = Vec::new();
    stack.iter().for_each(|node| node.read(&mut read));
    read
}

/// The window on its sheet. The kit's drawing of it cannot outlive its thread, so it ends here.
struct Shown(Rc<Sheet>);

impl std::ops::Deref for Shown {
    type Target = Sheet;
    fn deref(&self) -> &Sheet {
        &self.0
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        forget_surface(0);
    }
}

/// The window, drawn whole on a sheet.
fn window(to: Go) -> Shown {
    mutate(|screen| {
        screen.look(&Tree, true);
        screen.go(&Tree, &to);
    });
    as_it_is()
}

/// The window as it is now, drawn whole on a sheet.
fn as_it_is() -> Shown {
    let sheet = Shown(Rc::default());
    let surface: SurfaceRef = sheet.0.clone();
    init_vdom(surface.clone(), Files);
    commit_component(&surface, Files);
    sheet
}

/// The window begins again, as if nothing had been pressed.
fn anew() {
    mutate(|screen| {
        *screen = Screen::default();
        screen.look(&Tree, true);
    });
}

#[test]
fn a_right_click_on_a_row_opens_the_menu_of_that_row() {
    for (to, row, item) in [
        (Go::Folder(String::new()), "Notes", "Delete"),
        (Go::Folder(String::new()), "a.txt", "Open externally…"),
        (Go::Deleted, "1:id0", "Put back"),
    ] {
        let sheet = window(to);
        let rows = sheet.hearing("contextmenu");
        assert!(!sheet.drawn().contains(item));
        for id in &rows {
            dispatch_dom_event(&*sheet, "contextmenu", *id, 300.0, 120.0);
            if state(|s| s.menu_of(row)) == Some(120.0) {
                break;
            }
            // The click elsewhere takes that one away.
            mutate(|s| s.close());
            sheet.drawn();
        }
        assert_eq!(
            state(|s| s.up().cloned()),
            Some(Up::Menu(row.to_owned(), 120.0))
        );
        assert!(sheet.drawn().contains(item), "{row}");
        assert_eq!(state(|s| s.window.folder().to_owned()), "");
    }
}

#[test]
fn there_is_no_panel_and_with_nothing_to_say_no_strip() {
    let sheet = window(Go::Folder(String::new()));
    mutate(|s| s.press(&Tree, "a.txt"));
    rerender();
    let drawn = sheet.drawn();
    assert!(drawn.contains("row chosen"));
    assert!(!drawn.contains("panel") && !drawn.contains("strip"));

    // What cannot be deleted says so in the strip.
    let start = Instant::now();
    mutate(|s| s.act(&Tree, Does::Ask, || start));
    rerender();
    let drawn = sheet.drawn();
    assert!(drawn.contains("alertdialog") && drawn.contains("Delete “a.txt”?"));
    mutate(|s| s.act(&Tree, Does::Delete, || start + WAIT));
    rerender();
    let drawn = sheet.drawn();
    assert!(drawn.contains("strip") && !drawn.contains("panel"));
    assert!(drawn.contains("This file could not be deleted."));
}

#[test]
fn a_row_is_marked_while_its_file_is_open_and_while_kotton_asks() {
    let pencil = "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4";
    for (state, has_pencil, says) in [
        (OutsideState::Open, true, false),
        (OutsideState::Asking, false, true),
        (OutsideState::Closed, false, false),
    ] {
        let sheet = window(Go::Folder(String::new()));
        OUTSIDE.set(Some(state));
        sheet.drawn();
        mutate(|s| _ = s.told_outside(&Tree));
        rerender();
        let drawn = sheet.drawn();
        assert_eq!(drawn.contains(pencil), has_pencil, "{state:?}");
        assert_eq!(drawn.contains("Open externally"), has_pencil, "{state:?}");
        let words = "Waiting for your answer";
        assert_eq!(drawn.contains(words), says, "{state:?}");
        OUTSIDE.set(None);
        mutate(|s| _ = s.told_outside(&Tree));
    }
}

#[test]
fn a_row_says_saving_in_place_of_its_mark_until_the_save_is_in() {
    let sheet = window(Go::Folder(String::new()));
    let row = row(&sheet);
    // Files asked for it, so Kotton says each change of it to this start.
    TAKES.set(true);
    mutate(|s| {
        s.press(&Tree, "a.txt");
        s.act(&Tree, Does::OpenOutside, Instant::now);
    });
    TAKES.set(false);
    let told = |state| {
        OUTSIDE.set(state);
        mutate(|s| _ = s.told_outside(&Tree));
        rerender();
        sheet.drawn()
    };
    assert!(!told(Some(OutsideState::Open)).contains("Saving…"));
    let drawn = told(Some(OutsideState::Saving));
    assert!(drawn.contains("Saving…") && !drawn.contains(words::OPEN));
    let (read, _) = after(&sheet, dom("click", row));
    assert!(read.is_empty(), "{read:?}");
    let drawn = told(Some(OutsideState::Open));
    assert!(drawn.contains(words::OPEN) && !drawn.contains("Saving…"));
    told(None);
}

#[test]
fn a_file_cut_short_is_asked_after_the_first_draw_and_drawn_until_the_next_click() {
    for cut_short in [true, false] {
        CUT_SHORT.set(cut_short);
        DRAWS.set(0);
        ASKED_AFTER.take();
        let sheet = Shown(Rc::default());
        launch(sheet.0.clone());
        let asks = ASKED_AFTER.take();
        // It, and the drives that wait.
        assert!(asks.len() == 2 && !asks.contains(&0), "{asks:?}");
        let drawn = sheet.drawn();
        assert_eq!(drawn.contains(words::CUT_SHORT), cut_short);
        assert_eq!(drawn.contains("strip"), cut_short);
        mutate(|s| s.press(&Tree, "a.txt"));
        rerender();
        assert!(state(|s| s.foot().lines.is_empty()));
    }
}

/// Do that, and say what was asked of the store meanwhile and what was drawn.
fn after(sheet: &Shown, event: InputEvent) -> (Vec<&'static str>, String) {
    sheet.drawn();
    CALLS.take();
    input(&**sheet, event);
    (CALLS.take(), sheet.drawn())
}

fn dom(event_type: &str, element_id: u64) -> InputEvent {
    InputEvent::Dom(DomEvent {
        element_id,
        event_type: event_type.to_owned(),
        x: 300.0,
        y: 120.0,
        value: None,
    })
}

fn pointer(kind: PointerKind) -> InputEvent {
    InputEvent::Pointer(PointerEvent {
        kind,
        x: 300.0,
        y: 120.0,
        id: 0,
        modifiers: NONE,
    })
}

fn escape(pressed: bool) -> InputEvent {
    InputEvent::Key(KeyEvent {
        pressed,
        code: "Escape".to_owned(),
        character: None,
        modifiers: NONE,
    })
}

const NONE: ModifierFlags = ModifierFlags {
    shift: false,
    ctrl: false,
    alt: false,
    meta: false,
};

/// The row of `a.txt`, found by what a right click on it opens.
fn row(sheet: &Shown) -> u64 {
    let rows = sheet.hearing("contextmenu");
    let is_it = |id: &u64| {
        dispatch_dom_event(&**sheet, "contextmenu", *id, 300.0, 120.0);
        let is_it = state(|s| s.menu_of("a.txt")).is_some();
        mutate(|s| s.close());
        rerender();
        is_it
    };
    rows.into_iter().find(is_it).unwrap()
}

#[test]
fn a_click_that_changes_no_file_is_drawn_with_nothing_read() {
    let sheet = window(Go::Folder(String::new()));
    let row = row(&sheet);
    mutate(|s| s.go(&Tree, &Go::Folder(String::new())));
    rerender();

    let (read, drawn) = after(&sheet, pointer(PointerKind::Press));
    assert!(read.is_empty() && drawn.is_empty());
    let (read, drawn) = after(&sheet, dom("click", row));
    assert!(read.is_empty(), "{read:?}");
    assert!(drawn.contains("row chosen"));
    let (read, _) = after(&sheet, pointer(PointerKind::Release));
    assert!(read.is_empty(), "{read:?}");

    let (read, drawn) = after(&sheet, dom("contextmenu", row));
    assert!(read.is_empty(), "{read:?}");
    assert!(drawn.contains("Open externally…"));
    let (read, drawn) = after(&sheet, escape(true));
    assert!(read.is_empty() && !drawn.is_empty());
    assert!(state(|s| s.up().is_none()));
    let (read, _) = after(&sheet, escape(false));
    assert!(read.is_empty(), "{read:?}");

    // To turn to the window reads what it shows.
    let (read, _) = after(&sheet, InputEvent::Focus);
    assert!(read.contains(&"list"));
}

#[test]
fn a_double_click_on_a_file_asks_to_open_it_and_says_why_it_was_not() {
    let sheet = window(Go::Folder(String::new()));
    let row = row(&sheet);
    let (read, _) = after(&sheet, dom("click", row));
    assert!(read.is_empty(), "{read:?}");
    let (read, drawn) = after(&sheet, dom("click", row));
    assert_eq!(read, ["open_outside"]);
    assert!(drawn.contains("This file couldn’t be opened externally."));
}

#[test]
fn a_click_asks_about_a_file_opened_before_files_started_and_draws_its_end() {
    OUTSIDE.set(Some(OutsideState::Open));
    let sheet = window(Go::Folder(String::new()));
    let row = row(&sheet);
    mutate(|s| _ = s.look(&Tree, true));
    rerender();
    let (read, _) = after(&sheet, dom("click", row));
    assert_eq!(read, ["outside"]);
    OUTSIDE.set(Some(OutsideState::Closed));
    let (read, drawn) = after(&sheet, pointer(PointerKind::Release));
    assert_eq!(read, ["outside", "list"]);
    assert!(drawn.contains(words::DONE));
    OUTSIDE.set(None);
}

#[test]
fn the_sidebar_is_drawn_with_one_drive_and_with_three() {
    for held in [1, 3] {
        HELD.set(held);
        let drawn = window(Go::Folder(String::new())).drawn();
        for (n, name) in (1..).zip(["Home", "Household", "Scratch"]) {
            assert_eq!(drawn.contains(name), n <= held, "{name}");
        }
        let one = drawn.matches("\"Only on this computer\"").count();
        assert_eq!(one, held.div_ceil(2) as usize);
        assert_eq!(drawn.contains("Hosted by Attic"), held == 3);
        assert!(drawn.contains("Trash"));
    }
    HELD.set(1);
}

#[test]
fn the_heading_says_the_drives_name_and_nothing_else() {
    HELD.set(3);
    for (n, name) in [(1, "Home"), (2, "Household")] {
        let drawn = window(Go::Drive(Dir(n))).drawn();
        // Its row says it, and the heading, which says it too when the pointer rests on it.
        assert_eq!(drawn.matches(&format!("\"{name}\"")).count(), 3, "{name}");
        // Who keeps a drive is on the rows of the three alone.
        assert_eq!(drawn.matches("\"Only on this computer\"").count(), 2);
        // One of these is what the row says when the pointer rests on it.
        assert_eq!(drawn.matches("Attic").count(), 2);
        for other in ["keeps it", "1 copy", "2 copies", "\"dot\"", "Desk PC"] {
            assert!(!drawn.contains(other), "{other}");
        }
    }
    HELD.set(1);
}

fn key(code: &str, shift: bool) -> InputEvent {
    InputEvent::Key(KeyEvent {
        pressed: true,
        code: code.to_owned(),
        character: None,
        modifiers: ModifierFlags { shift, ..NONE },
    })
}

#[test]
fn new_drive_asks_and_draws_no_card_of_its_own() {
    let sheet = window(Go::Folder(String::new()));
    let asks = |id: &u64| after(&sheet, dom("click", *id)).0 == ["ask_new_drive"];
    let hears = sheet.hearing("click");
    assert_eq!(hears.iter().filter(|id| asks(id)).count(), 1);
    mutate(|s| s.go(&Tree, &Go::Folder(String::new())));
    rerender();

    // Tab is on it first, and only then do Enter and Space press it.
    for code in ["Enter", " "] {
        let (read, drawn) = after(&sheet, key(code, false));
        assert!(read.is_empty() && drawn.is_empty(), "{read:?}");
    }
    let (_, drawn) = after(&sheet, key("Tab", false));
    assert!(drawn.contains("side-row new stop"));
    for code in ["Enter", " "] {
        let (read, drawn) = after(&sheet, key(code, false));
        assert_eq!(read, ["ask_new_drive"], "{code:?}");
        assert!(!drawn.contains("alertdialog") && !drawn.contains("\"scrim\""));
        // The sheet's Kotton takes no ask, and that is all there is to say.
        let says = drawn.contains("No drive could be made.");
        assert_eq!(says, code == "Enter", "and it is said still");
    }
    assert_eq!(after(&sheet, key("a", false)).0, [""; 0]);

    // Then the settings of the drive, New folder, and the first again, and back.
    for asked in ["ask_drive_settings", "make_folder", "ask_new_drive"] {
        after(&sheet, key("Tab", false));
        assert_eq!(after(&sheet, key("Enter", false)).0, [asked]);
    }
    after(&sheet, key("Tab", true));
    assert_eq!(state(|s| s.stop()), Some(Does::NewFolder));
    let (_, drawn) = after(&sheet, pointer(PointerKind::Press));
    assert!(!drawn.is_empty(), "the pointer takes Tab off it");
    assert!(after(&sheet, key("Enter", false)).0.is_empty());

    // Under a question nothing is pressed.
    after(&sheet, key("Tab", false));
    mutate(|s| {
        s.press(&Tree, "a.txt");
        s.act(&Tree, Does::Ask, Instant::now);
    });
    let (read, drawn) = after(&sheet, key("Enter", false));
    assert!(read.is_empty() && drawn.is_empty(), "{read:?}");
}

#[test]
fn enter_with_ctrl_alt_or_meta_held_presses_nothing() {
    let sheet = window(Go::Folder(String::new()));
    after(&sheet, key("Tab", false));
    for code in ["Enter", " "] {
        for held in [
            ModifierFlags { ctrl: true, ..NONE },
            ModifierFlags { alt: true, ..NONE },
            ModifierFlags { meta: true, ..NONE },
        ] {
            let mut event = key(code, false);
            if let InputEvent::Key(key) = &mut event {
                key.modifiers = held;
            }
            let (read, drawn) = after(&sheet, event);
            assert!(read.is_empty() && drawn.is_empty(), "{code:?} {held:?}");
        }
    }
    assert_eq!(after(&sheet, key("Enter", false)).0, ["ask_new_drive"]);
}

#[test]
fn while_a_menu_is_open_enter_asks_for_no_card() {
    let sheet = window(Go::Folder(String::new()));
    let row = row(&sheet);
    after(&sheet, key("Tab", false));
    assert_eq!(state(|s| s.stop()), Some(Does::NewDrive));
    after(&sheet, dom("contextmenu", row));
    assert!(state(|s| s.menu_of("a.txt")).is_some());
    for code in ["Enter", " ", "Tab", "Enter"] {
        let (read, _) = after(&sheet, key(code, false));
        assert!(read.is_empty(), "{code:?}: {read:?}");
    }
    // The right click took Tab off it, so it is not there once the menu is gone.
    after(&sheet, escape(true));
    assert!(state(|s| s.up().is_none()));
    assert!(after(&sheet, key("Enter", false)).0.is_empty());
}

#[test]
fn the_new_drive_row_is_under_the_drives_and_above_trash() {
    for held in [0, 1, 3] {
        HELD.set(held);
        for to in [Go::Folder(String::new()), Go::Deleted] {
            let drawn = in_order(&window(to));
            let rows = drawn.iter().filter(|says| says.starts_with("side-row"));
            let rows: Vec<_> = rows.map(|row| row.replace(" chosen", "")).collect();
            let mut expected = vec!["side-row drive"; held as usize];
            expected.extend(["side-row new", "side-row last"]);
            assert_eq!(rows, expected);
        }
    }
    HELD.set(1);
}

/// The window as Files starts, with two drives that wait.
fn waited() -> Shown {
    WAITS.set(true);
    let sheet = Shown(Rc::default());
    launch(sheet.0.clone());
    sheet
}

#[test]
fn the_first_draw_is_made_before_the_drives_that_wait_are_asked_for() {
    let sheet = waited();
    let patches = sheet.0 .0.borrow().clone();
    let says = |patch: &Vec<u8>, name| String::from_utf8_lossy(patch).contains(name);
    assert!(says(&patches[0], "a.txt") && !says(&patches[0], "Photos"));
    assert!(patches[1..].iter().any(|patch| says(patch, "Photos")));
    WAITS.set(false);
}

#[test]
fn a_drive_that_waits_is_a_quieter_row_under_the_drives() {
    let _ = waited();
    HELD.set(3);
    let drawn = in_order(&window(Go::Folder(String::new())));
    let at = |says: &str| drawn.iter().position(|d| d == says).unwrap();
    let rows = drawn.iter().filter(|says| says.starts_with("side-row"));
    let rows: Vec<_> = rows.map(|row| row.replace(" chosen", "")).collect();
    let mut expected = vec!["side-row drive"; 3];
    expected.extend(["side-row drive waiting"; 2]);
    expected.extend(["side-row new", "side-row last"]);
    assert_eq!(rows, expected);
    // Its name and its keeper's are all it says, and where none is named, its name alone.
    let words = drawn[at("side-row drive waiting")..at("side-row new")].iter();
    let words: Vec<_> = words
        .filter(|says| says.starts_with(char::is_uppercase))
        .collect();
    assert_eq!(words, ["Photos", "Hosted by Harbour", "Papers"]);
    let sheet = style::css();
    assert!(sheet.contains(".waiting{color:var(--quiet)}"));
    HELD.set(1);
    WAITS.set(false);
}

#[test]
fn no_drives_yet_is_said_only_where_none_waits_either() {
    HELD.set(0);
    for waits in [true, false] {
        WAITS.set(waits);
        mutate(|s| {
            s.look(&Tree, true);
            s.read_waiting(&Tree);
        });
        let drawn = as_it_is().drawn();
        assert_eq!(drawn.contains("Photos"), waits);
        assert_eq!(drawn.contains(words::NO_DRIVES), !waits);
    }
    HELD.set(1);
}

#[test]
fn a_press_on_a_drive_that_waits_asks_for_its_card_and_draws_nothing_of_it() {
    drop(waited());
    let sheet = as_it_is();
    let hears = sheet.hearing("click");
    let was = state(|s| s.path());
    let mut asked = 0;
    for id in hears {
        let (read, drawn) = after(&sheet, dom("click", id));
        if read == ["ask_add_drive"] {
            asked += 1;
            // The sheet's Kotton takes no ask, and nothing is said of that either.
            assert!(!drawn.contains("alertdialog") && !drawn.contains("strip"));
        }
    }
    assert_eq!(asked, 2);
    assert_eq!(state(|s| s.path()), was);

    // Tab is on them before New drive, and Enter presses them.
    mutate(|s| _ = s.pointed());
    for asked in ["ask_add_drive", "ask_add_drive", "ask_new_drive"] {
        after(&sheet, key("Tab", false));
        assert_eq!(after(&sheet, key("Enter", false)).0, [asked]);
    }
    WAITS.set(false);
}

#[test]
fn drive_settings_is_drawn_left_of_import_for_any_drive_and_not_for_trash() {
    HELD.set(3);
    for (to, is_drawn) in [
        (Go::Drive(Dir(1)), true),
        (Go::Drive(Dir(2)), true),
        (Go::Deleted, false),
    ] {
        let drawn = in_order(&window(to.clone()));
        let at = |words: &str| drawn.iter().position(|says| says == words);
        assert_eq!(at("Drive settings").is_some(), is_drawn, "{to:?}");
        if is_drawn {
            assert!(at("Drive settings") < at("Import"));
        }
    }
    HELD.set(1);
}

#[test]
fn new_folder_is_drawn_beside_import_and_says_why_there_is_none() {
    for (to, is_drawn) in [(Go::Folder(String::new()), true), (Go::Deleted, false)] {
        let drawn = in_order(&window(to));
        let at = |words: &str| drawn.iter().position(|says| says == words);
        // The class of the next button is between them.
        let import = at("Import").map(|at| at - 2);
        assert_eq!(at("New folder"), import);
        assert_eq!(import.is_some(), is_drawn);
    }
    let presses = |at: usize| {
        anew();
        let sheet = window(Go::Folder(String::new()));
        let id = sheet.hearing("click").into_iter().nth(at)?;
        let (asked, drawn) = after(&sheet, dom("click", id));
        Some((asked == ["make_folder"]).then_some(drawn))
    };
    let made: Vec<String> = (0..).map_while(presses).flatten().collect();
    // The sheet's Kotton makes none.
    assert_eq!(made.len(), 1);
    assert!(made[0].contains("The folder could not be made."));
}

#[test]
fn a_folder_just_made_is_drawn_selected_and_under_its_menu_held() {
    let sheet = window(Go::Folder(String::new()));
    mutate(|s| s.window.pick("Notes"));
    rerender();
    assert!(sheet.drawn().contains("row chosen"));
    mutate(|s| s.menu("Notes", 0.0));
    rerender();
    let drawn = sheet.drawn();
    assert!(drawn.contains("row held") && !drawn.contains("row chosen"));
}

const LONG: &str = "The household’s photographs from the sea";

#[test]
fn a_long_step_of_the_path_is_cut_with_an_ellipsis() {
    let sheet = window(Go::Folder(LONG.to_owned()));
    let drawn = in_order(&sheet);
    let at = drawn.iter().position(|says| says == "crumb here").unwrap();
    let start = "The household’s photographs from th";
    let step = ["name", "cut-name", "start", start, "…e sea", "whole", LONG];
    assert_eq!(drawn[at + 1..][..step.len()], step);
    assert!(style::css().contains(".words .name,.crumb .name{"));
}

#[test]
fn a_long_drive_name_in_the_sidebar_is_cut_with_an_ellipsis() {
    NAMED.set(Some(LONG));
    let drawn = in_order(&window(Go::Deleted));
    NAMED.set(None);
    let at = drawn.iter().position(|says| says == "words").unwrap();
    let start = "The household’s photographs from th";
    let name = ["name", "cut-name", "start", start, "…e sea", "whole", LONG];
    assert_eq!(drawn[at + 1..][..name.len()], name);
}

#[test]
fn a_click_on_a_drive_reads_its_top_and_no_more() {
    HELD.set(3);
    let sheet = window(Go::Folder(String::new()));
    let hears = sheet.hearing("click");
    let mut read = Vec::new();
    for id in hears {
        let (asked, _) = after(&sheet, dom("click", id));
        if state(|s| s.window.dir()) == Dir(2) {
            read = asked;
            break;
        }
    }
    assert_eq!(read, ["list"]);
    HELD.set(1);
}

#[test]
fn with_no_drive_the_window_says_so_and_nothing_else() {
    HELD.set(0);
    let drawn = window(Go::Folder(String::new())).drawn();
    assert!(drawn.contains("No drives yet.") && drawn.contains("Trash"));
    for other in ["Import", "\"bar\"", "strip", "\"list\""] {
        assert!(!drawn.contains(other), "{other}");
    }
    HELD.set(1);
}

#[test]
fn the_picker_is_drawn_with_nothing_asked_and_then_that_it_is_working() {
    HELD.set(3);
    let sheet = window(Go::Folder(String::new()));
    let start = Instant::now();
    let act = |does, at: u32| {
        CALLS.take();
        sheet.drawn();
        mutate(|s| s.act(&Tree, does, || start + WAIT * at));
        rerender();
        (CALLS.take(), sheet.drawn())
    };
    mutate(|s| s.menu("a.txt", 0.0));
    let (asked, drawn) = act(Does::MoveTo, 0);
    assert!(asked.is_empty(), "{asked:?}");
    assert!(drawn.contains("Move “a.txt” to") && !drawn.contains("Move here"));
    let (asked, drawn) = act(Does::Into(0), 1);
    assert_eq!(asked, ["list"]);
    assert!(drawn.contains("Move here"));

    // The keys reach what is in it, with the ring on it.
    let (_, drawn) = after(&sheet, key("Tab", false));
    assert!(drawn.contains("row back stop"));
    let (_, drawn) = after(&sheet, key("Tab", true));
    assert!(drawn.contains("button primary stop"));
    let (asked, _) = after(&sheet, escape(true));
    assert!(asked.is_empty() && state(|s| s.places().is_none()));

    mutate(|s| s.menu("a.txt", 0.0));
    act(Does::MoveTo, 2);
    act(Does::Into(0), 3);
    let (asked, drawn) = act(Does::Place, 4);
    assert_eq!(asked, ["transfer", "move_to"]);
    assert!(drawn.contains("Moving “a.txt” to Household…") && drawn.contains("\"Cancel\""));
    let (asked, _) = act(Does::StopTransfer, 5);
    assert_eq!(asked, ["stop_transfer"]);
    HELD.set(1);
}

/// An event of the field, with what it holds.
fn of_field(event_type: &str, id: u64, value: Option<&str>) -> InputEvent {
    let InputEvent::Dom(event) = dom(event_type, id) else {
        unreachable!();
    };
    InputEvent::Dom(DomEvent {
        value: value.map(str::to_owned),
        ..event
    })
}

#[test]
fn a_row_being_renamed_is_a_field_that_has_the_keys() {
    let sheet = window(Go::Folder(String::new()));
    let begin = || {
        mutate(|s| s.menu("a.txt", 0.0));
        rerender();
        sheet.drawn();
        mutate(|s| s.act(&Tree, Does::Rename, Instant::now));
        rerender();
        let [blur] = sheet.hearing("blur")[..] else {
            panic!("one field listens for it");
        };
        let clicks = sheet.hearing("click");
        (blur, clicks, sheet.drawn())
    };
    let (id, clicks, drawn) = begin();
    assert!(drawn.contains("row chosen renaming") && !drawn.contains("Cancel"));
    let batch: MutationBatch = serde_json::from_str(&drawn).unwrap();
    let set = |name: &str| {
        let sets = batch.mutations.iter().filter_map(|m| match m {
            WireMutation::SetAttribute {
                id: of,
                name: is,
                value,
                ..
            } if *of == id && is == name => Some(serde_json::to_string(value).unwrap()),
            _ => None,
        });
        sets.collect::<Vec<_>>()
    };
    assert!(set("value")[0].contains("\"a.txt\""), "{:?}", set("value"));
    assert!(set("autofocus")[0].contains("true"));

    // A click in it is not the row's, which would leave the name.
    for click in clicks {
        after(&sheet, dom("click", click));
        assert!(state(|s| s.renaming().is_some()));
    }
    // What is typed is neither drawn back nor asked about, and no other key is the window's.
    let (read, drawn) = after(&sheet, of_field("input", id, Some("notes")));
    assert!(read.is_empty() && drawn.is_empty(), "{read:?} {drawn}");
    for code in ["Tab", "ArrowUp", "ArrowDown", " "] {
        let (read, drawn) = after(&sheet, key(code, false));
        assert!(read.is_empty() && drawn.is_empty(), "{code}");
    }
    let (read, drawn) = after(&sheet, key("Enter", false));
    assert_eq!(read, ["rename"]);
    assert!(drawn.contains("detail refused") && drawn.contains("“notes” is already here."));
    assert!(!drawn.contains("autofocus"), "the field stays as it is");
    // The words go as the name changes, and `value` is still not written.
    let (_, drawn) = after(&sheet, of_field("input", id, Some("note")));
    assert!(!drawn.is_empty() && !drawn.contains("\"value\",") && !drawn.contains("note"));

    let (read, drawn) = after(&sheet, escape(true));
    assert!(read.is_empty() && !drawn.is_empty() && state(|s| s.renaming().is_none()));
    let (id, ..) = begin();
    let (read, drawn) = after(&sheet, of_field("blur", id, None));
    assert!(read.is_empty() && !drawn.is_empty() && state(|s| s.renaming().is_none()));
}

#[test]
fn a_refused_name_is_said_in_the_line_of_its_row_which_stays_as_tall() {
    /// The row that is being renamed, up to its three dots.
    fn row() -> Vec<String> {
        let drawn = in_order(&as_it_is());
        let mut parts = drawn
            .into_iter()
            .skip_while(|says| says != "row chosen renaming");
        let row: Vec<_> = parts.by_ref().take_while(|says| says != "dots").collect();
        assert!(!row.is_empty() && parts.next().is_some());
        row
    }
    drop(window(Go::Folder(String::new())));
    mutate(|s| {
        s.menu("a.txt", 0.0);
        s.act(&Tree, Does::Rename, Instant::now);
    });
    let before = row();
    let field = before.iter().position(|says| says == "field").unwrap();
    assert!(before[field + 1..].contains(&"cell size".to_owned()));

    mutate(|s| {
        s.typed("notes".to_owned());
        s.rename(&Tree, Instant::now);
    });
    let after = row();
    // The words stand where the size and the time were, before the dots, and nothing else changed.
    assert_eq!(after[..=field], before[..=field]);
    let why = "“notes” is already here.";
    let said = ["detail refused", "name", "cut-name", "start"];
    let rest = ["“notes” is already ", "…here.", "whole", why];
    assert_eq!(after[field + 1..], [said, rest].concat());

    // Every row has the kit's one height, and one being renamed has no other, nor a second line.
    let look = look::css();
    let of_rows = look.split_once("\n.row{").unwrap().1;
    let of_rows = of_rows.split_once('}').unwrap().0;
    assert!(of_rows.contains(";height:var(--row-height);") && !of_rows.contains("wrap"));
    let css = style::css();
    assert!(css.contains("\n.renaming{cursor:default}\n"));
    assert_eq!(css.matches("renaming").count(), 1);
    assert!(css.contains("\n.refused{flex:1 1 0;min-width:0;"));
    // The words themselves are held to one line, as a name is.
    assert!(css.contains("\n.row .name,") && css.contains("{height:calc(1em * var(--leading));"));
}
