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
    SurfaceRef, SurfaceSink, WireMutation,
};

use kotton_sdk::fs::OutsideState;

use crate::choices::{Does, WAIT};
use crate::drives::Dir;
use crate::screen::{Go, Up};
use crate::store::{Tree, ASKED_AFTER, CALLS, CUT_SHORT, DRAWS, HELD, OUTSIDE, TAKES};
use crate::view::{input, launch, mutate, state, Files};
use crate::words;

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
    let sheet = Shown(Rc::default());
    let surface: SurfaceRef = sheet.0.clone();
    mutate(|screen| {
        screen.look(&Tree, true);
        screen.go(&Tree, &to);
    });
    init_vdom(surface.clone(), Files);
    commit_component(&surface, Files);
    sheet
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
        assert!(matches!(asks[..], [drawn] if drawn > 0), "{asks:?}");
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
        assert_eq!(drawn.contains("Kept by Attic"), held == 3);
        assert!(drawn.contains("Trash"));
    }
    HELD.set(1);
}

#[test]
fn the_heading_says_the_drives_name_and_nothing_else() {
    HELD.set(3);
    for (n, name) in [(1, "Home"), (2, "Household")] {
        let drawn = window(Go::Drive(Dir(n))).drawn();
        // Its row says it, and the heading.
        assert_eq!(drawn.matches(&format!("\"{name}\"")).count(), 2, "{name}");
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
