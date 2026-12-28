// SPDX-License-Identifier: AGPL-3.0-or-later
//! The window as it is drawn, and what a click on it leads to.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use kotton_sdk::render::{
    commit_component, dispatch_dom_event, forget_surface, init_vdom, rerender, MutationBatch,
    SurfaceRef, SurfaceSink, WireMutation,
};

use kotton_sdk::fs::OutsideState;

use crate::choices::{Does, WAIT};
use crate::screen::{Go, Up};
use crate::store::{Tree, ASKED_AFTER, CUT_SHORT, DRAWS, OUTSIDE};
use crate::view::{launch, mutate, state, Files};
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
    mutate(|screen| screen.go(&Tree, &to));
    init_vdom(surface.clone(), Files);
    commit_component(&surface, Files);
    sheet
}

#[test]
fn a_right_click_on_a_row_opens_the_menu_of_that_row() {
    for (to, row, item) in [
        (Go::Folder(String::new()), "Notes", "Delete"),
        (Go::Folder(String::new()), "a.txt", "Open externally…"),
        (Go::Deleted, "id0", "Put back"),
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
        OUTSIDE.set(Some(state));
        let sheet = window(Go::Folder(String::new()));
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
