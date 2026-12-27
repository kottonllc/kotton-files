// SPDX-License-Identifier: AGPL-3.0-or-later
//! The lengths that are only Files'. Every colour, the text sizes and the lengths that Kotton's
//! screens share are the kit's.

/// Below this width the time of a change gives its room to the name.
pub const NO_WHEN: u32 = 480;

/// Below this width the size of a deleted file does, and below the second when it was deleted.
/// The panel says both of the selected one.
pub const NO_SIZE: u32 = 900;
pub const NO_DELETED: u32 = 720;

/// In logical pixels.
const LENGTHS: &[(&str, u32)] = &[
    ("bar-height", 52),
    ("path-max", 100),
    ("crumb-max", 200),
    ("size-width", 80),
    ("when-width", 112),
    ("days-width", 88),
    ("arrow", 12),
    // `Delete now`, the widest button that asks a question in its own place, takes 115.
    ("choice-width", 116),
];

/// The custom properties.
pub fn css() -> String {
    let mut out = String::from(":root{");
    for (name, px) in LENGTHS {
        out.push_str(&format!("--{name}:{px}px;"));
    }
    out + "}"
}
