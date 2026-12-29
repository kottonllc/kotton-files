// SPDX-License-Identifier: AGPL-3.0-or-later
//! The lengths that are only Files'. Every colour, the text sizes and the lengths that Kotton's
//! screens share are the kit's.

use kotton_sdk::look::LIGHT;

/// Below this width the time of a change gives its room to the name.
pub const NO_WHEN: u32 = 480;

/// Below this width the size of a deleted file does, and below the second when it was deleted.
pub const NO_SIZE: u32 = 932;
pub const NO_DELETED: u32 = 752;

/// The width of the sidebar, which is wider than the kit's: a drive has a line under its name.
pub const SIDE: u32 = 232;

/// In logical pixels.
const LENGTHS: &[(&str, u32)] = &[
    ("side-width", SIDE),
    ("drive-height", 52),
    ("bar-height", 52),
    ("path-max", 100),
    ("crumb-max", 200),
    ("size-width", 80),
    ("when-width", 112),
    ("days-width", 88),
    ("arrow", 12),
    ("choice-width", 116),
    ("dots", DOTS),
    ("mark", 16),
    ("ring", 2),
    ("radius-inner", 6),
    ("field-height", 30),
    ("field-pad", FIELD_PAD),
    // What puts the first letter of the field where that of the name was.
    ("field-out", FIELD_PAD + HAIR),
    ("item-height", ITEM),
    ("menu-width", 208),
    ("list-min", 320),
    ("list-max", 440),
    ("strip-height", STRIP),
    ("ask-width", 360),
    ("places-height", 5 * ROW),
];

/// The side of the three dots at the end of a row, and the height of one item of a menu.
const DOTS: u32 = 28;
const ITEM: u32 = 32;

/// What is between the edge of a field and its words.
const FIELD_PAD: u32 = 7;

/// The least height of a line at the bottom of the window.
const STRIP: u32 = 40;

/// The kit's, which it keeps to itself: a row, a hair, and the two smallest gaps.
const ROW: u32 = 44;
const HAIR: u32 = 1;
const GAP_SMALL: u32 = 4;
const GAP: u32 = 8;

/// What lies under a menu and under a question, in a light window and in a dark one. The kit has
/// neither.
const SHADES: [(&str, &str, &str); 2] = [
    (
        "lift",
        "0 6px 20px rgba(42,36,33,.14)",
        "0 6px 20px rgba(0,0,0,.45)",
    ),
    ("dim", "rgba(42,36,33,.28)", "rgba(0,0,0,.5)"),
];

/// The field that a name is typed in, alike in a light window and in a dark one: the renderer marks
/// what is selected in it in one light blue, which dark words on white are read through.
const FIELD: [(&str, &str); 2] = [("field", LIGHT.raised), ("field-ink", LIGHT.ink)];

/// Where in its row a menu begins: under the dots, or over them where the window ends too soon
/// below. `y` is how far down the window the pointer was, which is somewhere in the row, and the
/// row can be up to its own height lower, so a menu can go over the dots a little early.
///
/// Nothing tells an app how tall its window is or where in it a row is drawn, so the sheet
/// decides: the sum is the whole way up or none of it. A menu ends above the `strips` at the bottom
/// of the window.
pub fn menu_top(y: f64, items: u32, lines: u32, strips: u32) -> String {
    let tall = items * ITEM + lines * (HAIR + 2 * GAP_SMALL) + 2 * (GAP_SMALL + HAIR);
    let below = (ROW + DOTS) / 2 + GAP_SMALL;
    let up = DOTS + 2 * GAP_SMALL + tall;
    let end = y.round() + f64::from(below + tall + GAP + strips * STRIP);
    format!("top:calc({below}px + clamp(-{up}px, (100vh - {end}px) * 9999, 0px))")
}

/// The custom properties.
pub fn css() -> String {
    let mut out = String::from(":root{");
    for (name, px) in LENGTHS {
        out.push_str(&format!("--{name}:{px}px;"));
    }
    for (name, colour) in FIELD {
        out.push_str(&format!("--{name}:{colour};"));
    }
    let mut dark = String::new();
    for (name, light, other) in SHADES {
        out.push_str(&format!("--{name}:{light};"));
        dark.push_str(&format!("--{name}:{other};"));
    }
    format!("{out}}}\n@media (prefers-color-scheme:dark){{:root{{{dark}}}}}")
}
