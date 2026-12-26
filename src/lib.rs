// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files: a plain file explorer over what a person keeps.
//!
//! `tokens` names every colour, length and type size once and `style` lays the window out
//! with them. `window` decides what the window shows, `words` says it. Those four are plain
//! Rust, tested on the host. `view` draws the window with the kit, `store` asks for the
//! files, and `app` hands both to the contract.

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
