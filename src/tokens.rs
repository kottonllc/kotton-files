// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every colour, length and type size Files draws with.
//!
//! The greens are the desk's. The rest are the light theme's in kuid's `ui/tokens.css`, which
//! dresses the frame around this window. There is one palette, because nothing tells an app
//! which theme the person is in.

/// Behind everything.
pub const GROUND: &str = "#F9F7F6";
/// The strip about the file that is selected.
pub const RAISED: &str = "#FFFFFF";
/// A line between two parts of the window, and a quiet button's outline.
pub const RULE: &str = "#DED9D5";
/// Under the pointer.
pub const HOVER: &str = "#EDEAE7";
/// Names and sentences.
pub const INK: &str = "#2A2421";
/// Sizes, dates and the way back up the path.
pub const QUIET: &str = "#59524E";
/// A folder, and the one thing to press.
pub const ACCENT: &str = "#1F4A3F";
/// The accent under the pointer.
pub const ACCENT_DEEP: &str = "#173A31";
/// A word on the accent.
pub const ACCENT_INK: &str = "#F3EFE2";
/// Behind the file that is selected.
pub const CHOSEN: &str = "#C4D6CC";
/// Deleting, and why something could not be done.
pub const DANGER: &str = "#993331";
/// A word on it.
pub const DANGER_INK: &str = "#FFFFFF";

/// The face kuid carries, and what stands in for a letter it lacks.
pub const FACE: &str = "\"Geist\", system-ui, sans-serif";

/// Below this width the date gives its room to the name.
pub const NARROW: u32 = 480;

/// The lengths, in logical pixels.
const LENGTHS: &[(&str, u32)] = &[
    ("hair", 1),
    ("gap-small", 4),
    ("gap", 8),
    ("gap-wide", 12),
    ("pad", 16),
    ("radius", 10),
    ("row-height", 44),
    ("bar-height", 52),
    ("path-max", 100),
    ("strip-height", 64),
    // Four lines and a half, so that a longer name is seen to go on.
    ("name-max", 98),
    ("button-height", 36),
    ("button-width", 88),
    ("crumb-max", 200),
    ("size-width", 80),
    ("when-width", 112),
    ("icon", 20),
    ("arrow", 12),
    ("text-small", 13),
    ("text", 15),
];

/// The custom properties, as one `:root` rule.
pub fn css() -> String {
    let mut out = String::from(":root{");
    for (name, value) in [
        ("ground", GROUND),
        ("raised", RAISED),
        ("rule", RULE),
        ("hover", HOVER),
        ("ink", INK),
        ("quiet", QUIET),
        ("accent", ACCENT),
        ("accent-deep", ACCENT_DEEP),
        ("accent-ink", ACCENT_INK),
        ("chosen", CHOSEN),
        ("danger", DANGER),
        ("danger-ink", DANGER_INK),
        ("face", FACE),
        ("weight", "400"),
        ("weight-strong", "600"),
        ("leading", "1.45"),
    ] {
        out.push_str(&format!("--{name}:{value};"));
    }
    for (name, px) in LENGTHS {
        out.push_str(&format!("--{name}:{px}px;"));
    }
    out.push('}');
    out
}
