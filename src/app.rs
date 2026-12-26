// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files as the contract sees it.

use kotton_sdk::_generated::kotton::app::surface::InputEvent;
use kotton_sdk::prelude::*;
use kotton_sdk::surface::Surface;

use crate::store::Tree;
use crate::style;
use crate::view::{mutate, Files};

struct App;

// The kit's `app!` has no place for a style sheet or for what is read before the first draw.
impl Guest for App {
    fn on_launch(first: Surface, _args: Vec<(String, String)>) -> Result<(), String> {
        let surface = surface_ref(first);
        commit_css(&*surface, &style::css());
        mutate(|window| window.open(&Tree, ""));
        init_vdom(surface.clone(), Files);
        kotton_sdk::state::register_rerender(rerender);
        commit_component(&surface, Files);
        Ok(())
    }

    fn on_input(surface: &Surface, event: InputEvent) {
        route_input(surface, event);
    }

    fn on_message(_msg: String) -> Result<(), String> {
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
