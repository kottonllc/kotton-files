// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every colour, length and type size Files draws with.
//!
//! The greens are the desk's. The light theme's other colours are the light theme's in kuid's
//! `ui/tokens.css`, which dresses the frame around this window. The dark theme is the desk's deep
//! green set, with the same file's dark red.

/// One theme's colours.
pub struct Palette {
    /// Behind everything.
    pub ground: &'static str,
    /// The strip about the file that is selected.
    pub raised: &'static str,
    /// A line between two parts of the window, and a quiet button's outline.
    pub rule: &'static str,
    /// Under the pointer.
    pub hover: &'static str,
    /// Names and sentences.
    pub ink: &'static str,
    /// Sizes, dates and the way back up the path.
    pub quiet: &'static str,
    /// A folder, and the one thing to press.
    pub accent: &'static str,
    /// The accent under the pointer.
    pub accent_deep: &'static str,
    /// A word on the accent.
    pub accent_ink: &'static str,
    /// Behind the file that is selected.
    pub chosen: &'static str,
    /// Deleting, and why something could not be done.
    pub danger: &'static str,
    /// A word on it.
    pub danger_ink: &'static str,
}

pub const LIGHT: Palette = Palette {
    ground: "#F9F7F6",
    raised: "#FFFFFF",
    rule: "#DED9D5",
    hover: "#EDEAE7",
    ink: "#2A2421",
    quiet: "#59524E",
    accent: "#1F4A3F",
    accent_deep: "#173A31",
    accent_ink: "#F3EFE2",
    chosen: "#C4D6CC",
    danger: "#993331",
    danger_ink: "#FFFFFF",
};

pub const DARK: Palette = Palette {
    ground: "#0E211C",
    raised: "#122822",
    rule: "#2A4A41",
    hover: "#16302A",
    ink: "#F3EFE2",
    quiet: "#C4D6CC",
    accent: "#8FD0B4",
    accent_deep: "#C4D6CC",
    accent_ink: "#0A1915",
    chosen: "#2A4A41",
    danger: "#EE8B83",
    danger_ink: "#0E0C0B",
};

impl Palette {
    /// Each colour, by the name of its custom property.
    pub fn colours(&self) -> [(&'static str, &'static str); 12] {
        [
            ("ground", self.ground),
            ("raised", self.raised),
            ("rule", self.rule),
            ("hover", self.hover),
            ("ink", self.ink),
            ("quiet", self.quiet),
            ("accent", self.accent),
            ("accent-deep", self.accent_deep),
            ("accent-ink", self.accent_ink),
            ("chosen", self.chosen),
            ("danger", self.danger),
            ("danger-ink", self.danger_ink),
        ]
    }
}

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

/// The custom properties: a `:root` rule for the light theme and every length, and one for the
/// dark theme's colours, which holds while the window is dark.
pub fn css() -> String {
    let rule = |properties: &[(&str, &str)]| {
        let mut out = String::from(":root{");
        for (name, value) in properties {
            out.push_str(&format!("--{name}:{value};"));
        }
        out
    };
    let mut out = rule(&LIGHT.colours());
    for (name, value) in [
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
    let dark = rule(&DARK.colours());
    out.push_str(&format!(
        "}}\n@media (prefers-color-scheme:dark){{{dark}}}}}"
    ));
    out
}
