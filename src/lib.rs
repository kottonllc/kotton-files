// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files: a plain file explorer over what a person keeps.
//!
//! The kit's shared look holds the colours, the text sizes and the parts every screen has;
//! `tokens` names the lengths that are only Files', and `style` lays the window out with both.
//! `screen` holds the sidebar and what is beside it, `window` a folder and `deleted` what was
//! deleted, `outside` the files open in another program, `choices` the buttons for what is selected, and `words` says it all. Those are plain
//! Rust, tested on the host. `view` draws the window with the kit, `store` asks for the files, and
//! `app` hands both to the contract.

pub mod choices;
pub mod deleted;
pub mod outside;
pub mod screen;
pub mod style;
pub mod tokens;
pub mod window;
pub mod words;

#[cfg(target_family = "wasm")]
mod app;
#[cfg(target_family = "wasm")]
mod store;
#[cfg(target_family = "wasm")]
mod view;

#[cfg(test)]
mod tests;
