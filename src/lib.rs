// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files: a plain file explorer over what a person keeps.
//!
//! The kit's shared look holds the colours, the text sizes and the parts every screen has;
//! `tokens` names the lengths that are only Files', and `style` lays the window out with both.
//! `drives` holds what each drive is, `screen` the sidebar and what is beside it, `window` a folder and `deleted` what was
//! deleted, `outside` the files open in another program, `choices` what a menu offers and what
//! answers a question, `across` a thing on its way to another drive, `rename` a row whose name is being changed, and `words` says it all. Those are plain Rust, tested on the host. `view`
//! draws the window with the kit, `store` asks for the files, and `app` hands both to the contract.

pub mod across;
pub mod choices;
pub mod deleted;
pub mod drives;
pub mod outside;
pub mod rename;
pub mod screen;
pub mod style;
pub mod tokens;
pub mod window;
pub mod words;

#[cfg(target_family = "wasm")]
mod app;
#[cfg(target_family = "wasm")]
mod store;
// A test draws the window over files of its own.
#[cfg(all(test, not(target_family = "wasm")))]
#[path = "tests/store.rs"]
mod store;
#[cfg(any(target_family = "wasm", test))]
mod view;

#[cfg(all(test, not(target_family = "wasm")))]
mod tests;
