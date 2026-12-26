// SPDX-License-Identifier: AGPL-3.0-or-later
//! The window, drawn with the kit. What it shows is `window`'s to decide.

use std::rc::Rc;

use kotton_sdk::prelude::*;

use crate::store::{now, Tree};
use crate::tokens::{Palette, DARK, LIGHT};
use crate::window::{Body, End, Entry, Strip, Window};
use crate::words;

kotton_sdk::app_state!(Window);

// Words in a flex box, such as a button, are in an element of their own. Blitz gives words that lie
// loose in one their colour once, and they would keep it when the theme changed.

#[component]
pub fn Files() -> Element {
    let (folder, path, body) = state(|w| (w.folder().to_owned(), w.path(), w.body()));
    // The path and the list are each a list of one, keyed by the folder, so that both are new
    // elements in each folder and start at their tops.
    rsx! {
        div { class: "files",
            for (folder , path) in [(folder.clone(), path)] {
                Path { key: "{folder}", path }
            }
            match body {
                Body::Empty => rsx! {
                    div { class: "said", div { "{words::EMPTY}" } }
                },
                Body::Trouble(why) => rsx! {
                    div { class: "said", role: "alert",
                        div { "{why}" }
                        TryAgain {}
                    }
                },
                Body::Rows => rsx! {
                    for folder in [folder] {
                        Rows { key: "{folder}" }
                    }
                },
            }
            Chosen {}
        }
    }
}

#[component]
fn Path(path: Vec<(String, String)>) -> Element {
    let last = path.len() - 1;
    rsx! {
        div { class: "path", role: "navigation", "aria-label": "Path",
            for (i , (name , to)) in path.into_iter().enumerate() {
                div { key: "{to}", class: "step",
                    if i > 0 {
                        Arrow {}
                    }
                    div {
                        class: if i == last { "crumb here" } else { "crumb" },
                        role: "button",
                        tabindex: "0",
                        onclick: {
                            let to = to.clone();
                            move |_| update(|w| w.open(&Tree, &to))
                        },
                        "{name}"
                    }
                }
            }
        }
    }
}

#[component]
fn Rows() -> Element {
    let now = now();
    let (rows, end) = state(|w| (w.rows().to_vec(), w.end()));
    let chosen = state(|w| w.strip().map(|(e, _)| e.path.clone()));
    rsx! {
        div { class: "list", role: "list",
            for entry in rows {
                Row {
                    key: "{entry.path}",
                    chosen: chosen.as_ref() == Some(&entry.path),
                    when: entry.modified.map(|at| words::when(at, now)).unwrap_or_default(),
                    entry: entry.clone(),
                }
            }
            match end {
                End::All => rsx! {},
                End::More => rsx! {
                    div {
                        class: "row more",
                        role: "button",
                        tabindex: "0",
                        onclick: move |_| update(|w| w.more(&Tree)),
                        div { "Show more" }
                    }
                },
                End::Trouble(why) => rsx! {
                    div { class: "cut", role: "alert",
                        div { "{why}" }
                        TryAgain {}
                    }
                },
            }
        }
    }
}

#[component]
fn Row(entry: Rc<Entry>, when: String, chosen: bool) -> Element {
    let name = entry.name().to_owned();
    // A folder's own size is not that of what is in it, so it has none here.
    let size = if entry.is_dir {
        String::new()
    } else {
        words::size(entry.size)
    };
    let is_dir = entry.is_dir;
    let path = entry.path.clone();
    rsx! {
        div {
            class: if chosen { "row chosen" } else { "row" },
            role: "button",
            tabindex: "0",
            onclick: move |_| update(|w| w.press(&Tree, &path)),
            if is_dir {
                FolderIcon {}
            } else {
                FileIcon {}
            }
            div { class: "name", "{name}" }
            div { class: "size", "{size}" }
            div { class: "when", "{when}" }
        }
    }
}

/// The strip about the selected file.
#[component]
fn Chosen() -> Element {
    let Some((path, name, size, strip)) = state(|w| {
        w.strip().map(|(e, strip)| {
            let name = e.name().to_owned();
            (e.path.clone(), name, words::size(e.size), strip)
        })
    }) else {
        return rsx! {};
    };
    // Keyed by the file, so that a long name scrolled down leaves the next one at its start.
    rsx! {
        for (path , name , size) in [(path, name, size)] {
            About { key: "{path}", name, size, strip }
        }
    }
}

#[component]
fn About(name: String, size: String, strip: Strip) -> Element {
    match strip {
        // `Keep` is where `Delete` was, so that a second click in one place deletes nothing.
        Strip::Asking => rsx! {
            div { class: "strip", role: "alertdialog", "aria-label": "Delete this file?",
                div { class: "about",
                    div { class: "name", "{name}" }
                    div { class: "fact", "Delete this file?" }
                }
                div {
                    class: "button sure",
                    role: "button",
                    tabindex: "0",
                    onclick: move |_| update(|w| w.delete(&Tree)),
                    div { "Delete" }
                }
                div {
                    class: "button",
                    role: "button",
                    tabindex: "0",
                    onclick: move |_| update(|w| w.keep()),
                    div { "Keep" }
                }
            }
        },
        Strip::Gone => rsx! {
            div { class: "strip",
                div { class: "about",
                    div { class: "name", "{name}" }
                    div { class: "why", role: "alert", "{words::GONE}" }
                }
            }
        },
        Strip::About | Strip::Kept(_) => rsx! {
            div { class: "strip",
                div { class: "about",
                    div { class: "name", "{name}" }
                    if let Strip::Kept(why) = strip {
                        div { class: "why", role: "alert", "{why}" }
                    } else {
                        div { class: "fact", "{size}" }
                    }
                }
                div {
                    class: "button delete",
                    role: "button",
                    tabindex: "0",
                    onclick: move |_| update(|w| w.ask()),
                    div { "Delete" }
                }
            }
        },
    }
}

#[component]
fn TryAgain() -> Element {
    rsx! {
        div {
            class: "button go",
            role: "button",
            tabindex: "0",
            onclick: move |_| update(|w| w.more(&Tree)),
            div { "Try again" }
        }
    }
}

// An icon's colours are written into it: a custom property does not resolve inside an SVG, and
// Blitz reads `currentColor` there only as it first lays the icon out, so one icon would keep its
// colours when the theme changed. Each is drawn for both themes, and the style sheet shows one.
const THEMES: [(&str, Palette); 2] = [("on-light", LIGHT), ("on-dark", DARK)];

#[component]
fn FolderIcon() -> Element {
    rsx! {
        for (on , palette) in THEMES {
            svg { class: "icon {on}", view_box: "0 0 24 24", "aria-hidden": "true",
                path {
                    d: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
                    fill: palette.accent,
                }
            }
        }
    }
}

#[component]
fn FileIcon() -> Element {
    rsx! {
        for (on , palette) in THEMES {
            svg { class: "icon {on}", view_box: "0 0 24 24", "aria-hidden": "true",
                path {
                    d: "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5",
                    fill: palette.raised,
                    stroke: palette.quiet,
                    stroke_width: "1.5",
                    stroke_linejoin: "round",
                }
            }
        }
    }
}

#[component]
fn Arrow() -> Element {
    rsx! {
        for (on , palette) in THEMES {
            svg { class: "arrow {on}", view_box: "0 0 24 24", "aria-hidden": "true",
                path {
                    d: "M9 6l6 6-6 6",
                    fill: "none",
                    stroke: palette.quiet,
                    stroke_width: "2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                }
            }
        }
    }
}
