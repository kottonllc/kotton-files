// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files as the contract sees it.

use kotton_sdk::_generated::kotton::app::surface::{InputEvent, PointerKind};
use kotton_sdk::prelude::*;
use kotton_sdk::surface::Surface;
use kotton_sdk::{fs, look};

use crate::screen::Go;
use crate::store::Tree;
use crate::style;
use crate::view::{mutate, state, Files};

struct App;

/// Whether what is shown is read again after this event. Nothing tells an app that a folder
/// changed, so Files looks when the person turns to its window or does something in it: once for
/// each click or key let go, and not for a pointer passing over.
fn looks_again(event: &InputEvent) -> bool {
    match event {
        InputEvent::Focus | InputEvent::Dom(_) => true,
        InputEvent::Pointer(pointer) => pointer.kind == PointerKind::Release,
        InputEvent::Key(key) => !key.pressed,
        _ => false,
    }
}

// The kit's `app!` has no place for a style sheet or for what is read before the first draw.
impl Guest for App {
    fn on_launch(first: Surface, _args: Vec<(String, String)>) -> Result<(), String> {
        let surface = surface_ref(first);
        commit_css(&*surface, &(look::css() + &style::css()));
        mutate(|screen| {
            screen.go(&Tree, &Go::Folder(String::new()));
            screen.look(&Tree, true);
        });
        init_vdom(surface.clone(), Files);
        kotton_sdk::state::register_rerender(rerender);
        commit_component(&surface, Files);
        Ok(())
    }

    fn on_input(surface: &Surface, event: InputEvent) {
        // The kit gives no listener a key.
        if matches!(&event, InputEvent::Key(key) if key.pressed && key.code == "Escape") {
            let mut changed = false;
            mutate(|screen| changed = screen.escape());
            if changed {
                rerender();
            }
        }
        let looks = looks_again(&event);
        let listed = state(|screen| screen.listings());
        route_input(surface, event);
        // After the click, so that no row moves under it.
        if looks {
            let just_read = state(|screen| screen.listings()) != listed;
            let mut changed = false;
            mutate(|screen| changed = screen.look(&Tree, just_read));
            if changed {
                rerender();
            }
        }
    }

    // A frame says only that a transfer or a file open outside changed, and may come from anyone. What is shown is
    // what Kotton answers when it is asked.
    fn on_message(msg: String) -> Result<(), String> {
        let mut changed = false;
        if fs::transfer_changed(&msg) {
            mutate(|screen| changed = screen.told(&Tree));
        } else if fs::outside_changed(&msg) {
            mutate(|screen| changed = screen.told_outside(&Tree));
        }
        if changed {
            rerender();
        }
        Ok(())
    }

    fn on_surface_error(reason: String) {
        kotton_sdk::handle_surface_error(reason);
    }

    fn on_terminate() -> Result<(), String> {
        Ok(())
    }
}

kotton_sdk::export_app!(App);
