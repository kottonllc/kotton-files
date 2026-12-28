// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files as the contract sees it.

use kotton_sdk::_generated::kotton::app::surface::InputEvent;
use kotton_sdk::prelude::*;
use kotton_sdk::surface::Surface;
use kotton_sdk::{fs, look};

use crate::store::Tree;
use crate::style;
use crate::view::{input, launch, mutate};

struct App;

// The kit's `app!` has no place for a style sheet or for what is read before the first draw.
impl Guest for App {
    fn on_launch(first: Surface, _args: Vec<(String, String)>) -> Result<(), String> {
        let surface = surface_ref(first);
        commit_css(&*surface, &(look::css() + &style::css()));
        launch(surface);
        Ok(())
    }

    fn on_input(surface: &Surface, event: InputEvent) {
        input(surface, event);
    }

    // A frame says only that a transfer, a file open outside or the drives changed, and may come from
    // anyone. What is shown is what Kotton answers when it is asked.
    fn on_message(msg: String) -> Result<(), String> {
        let mut changed = false;
        if fs::transfer_changed(&msg) {
            mutate(|screen| changed = screen.told(&Tree));
        } else if fs::outside_changed(&msg) {
            mutate(|screen| changed = screen.told_outside(&Tree));
        } else if fs::drives_changed(&msg) {
            mutate(|screen| changed = screen.told_drives(&Tree));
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
