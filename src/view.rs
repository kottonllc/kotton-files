// SPDX-License-Identifier: AGPL-3.0-or-later
//! The window, drawn with the kit. What it shows is `screen`'s to decide.

use std::rc::Rc;

use kotton_sdk::look::{Palette, DARK, LIGHT};
use kotton_sdk::prelude::*;

use crate::deleted::{self, Kept, Panel};
use crate::screen::{Go, Screen};
use crate::store::{now, Tree};
use crate::window::{Body, End, Entry, Strip};
use crate::words;

kotton_sdk::app_state!(Screen);

// Words in a flex box, such as a button, are in an element of their own. Blitz gives words that lie
// loose in one their colour once, and they would keep it when the theme changed.

#[component]
pub fn Files() -> Element {
    rsx! {
        div { class: "screen",
            Sidebar {}
            if state(|s| s.deleted.is_some()) {
                Deleted {}
            } else {
                Folder {}
            }
        }
    }
}

#[component]
fn Sidebar() -> Element {
    rsx! {
        div { class: "sidebar", role: "navigation", "aria-label": "Places",
            for (name , to , here) in state(|s| s.sidebar()) {
                SideRow { key: "{name}", name, to, here }
            }
        }
    }
}

#[component]
fn SideRow(name: &'static str, to: Go, here: bool) -> Element {
    let last = if to == Go::Deleted { " last" } else { "" };
    let chosen = if here { " chosen" } else { "" };
    let shape = match name {
        "Documents" => Shape::Page,
        "Photos" => Shape::Picture,
        _ if to == Go::Deleted => Shape::Bin,
        _ => Shape::Tray,
    };
    rsx! {
        div {
            class: "side-row{last}{chosen}",
            role: "button",
            tabindex: "0",
            "aria-current": if here { "page" } else { "false" },
            onclick: move |_| update(|s| s.go(&Tree, &to)),
            Icon { shape }
            div { class: "name", "{name}" }
        }
    }
}

#[component]
fn Folder() -> Element {
    let (folder, body) = state(|s| (s.window.folder().to_owned(), s.window.body()));
    // The path and the list are each a list of one, keyed by the folder, so that both are new
    // elements in each folder and start at their tops.
    rsx! {
        div { class: "main",
            for (folder , path) in [(folder.clone(), state(|s| s.path()))] {
                Bar { key: "{folder}", path, deletes: !folder.is_empty() }
            }
            match body {
                Body::Empty => rsx! {
                    div { class: "empty", div { "{words::EMPTY}" } }
                },
                Body::Trouble(why) => rsx! {
                    div { class: "empty", role: "alert",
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

/// Where the person is, each step a way back, and what can be done with the folder there.
#[component]
fn Bar(path: Vec<(String, Go)>, deletes: bool) -> Element {
    let last = path.len() - 1;
    rsx! {
        div { class: "bar",
            div { class: "path", role: "navigation", "aria-label": "Path",
                for (i , (name , to)) in path.into_iter().enumerate() {
                    div { key: "{i}", class: "step",
                        if i > 0 {
                            Icon { shape: Shape::Arrow }
                        }
                        div {
                            class: if i == last { "crumb here" } else { "crumb" },
                            role: "button",
                            tabindex: "0",
                            onclick: move |_| update(|s| s.go(&Tree, &to)),
                            "{name}"
                        }
                    }
                }
            }
            if deletes {
                Button { says: "Delete folder", onclick: move |_| update(|s| s.window.ask_folder()) }
            }
            if state(|s| s.offers_deleted()) {
                div {
                    class: "button bin",
                    role: "button",
                    tabindex: "0",
                    "aria-label": words::DELETED,
                    onclick: move |_| update(|s| s.go(&Tree, &Go::Deleted)),
                    Icon { shape: Shape::Bin }
                }
            }
        }
    }
}

#[component]
fn Rows() -> Element {
    let now = now();
    let (rows, end) = state(|s| (s.window.rows().to_vec(), s.window.end()));
    let chosen = state(|s| s.window.strip().map(|(e, _)| e.path.clone()));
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
            Rest { end }
        }
    }
}

/// What follows the last row.
#[component]
fn Rest(end: End) -> Element {
    match end {
        End::All => rsx! {},
        End::More => rsx! {
            div {
                class: "row more",
                role: "button",
                tabindex: "0",
                onclick: more,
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

fn more(_: Event<MouseData>) {
    update(|s| match &mut s.deleted {
        Some(deleted) => deleted.more(&Tree),
        None => s.window.more(&Tree),
    });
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
    let shape = if entry.is_dir {
        Shape::Folder
    } else {
        Shape::File
    };
    let path = entry.path.clone();
    rsx! {
        div {
            class: if chosen { "row chosen" } else { "row" },
            role: "button",
            tabindex: "0",
            onclick: move |_| update(|s| s.window.press(&Tree, &path)),
            Icon { shape }
            div { class: "name", "{name}" }
            div { class: "cell size", "{size}" }
            div { class: "cell when", "{when}" }
        }
    }
}

/// The panel about the selected file, or the question about the open folder.
#[component]
fn Chosen() -> Element {
    let Some((entry, strip)) = state(|s| s.window.strip().map(|(e, strip)| (e.clone(), strip)))
    else {
        return rsx! {};
    };
    // Keyed by the file, so that a long name scrolled down leaves the next one at its start.
    rsx! {
        for entry in [entry] {
            About { key: "{entry.path}", entry: entry.clone(), strip }
        }
    }
}

#[component]
fn About(entry: Entry, strip: Strip) -> Element {
    let name = entry.name().to_owned();
    let size = if entry.is_dir {
        String::new()
    } else {
        words::size(entry.size)
    };
    match strip {
        // `Cancel` is where `Delete` was, so that a second click in one place deletes nothing.
        Strip::Asking => rsx! {
            Question { asks: words::delete(&name, entry.is_dir),
                Button {
                    says: "Delete",
                    class: "primary",
                    onclick: move |_| update(|s| s.window.delete(&Tree)),
                }
                Button { says: "Cancel", onclick: move |_| update(|s| s.window.keep()) }
            }
        },
        Strip::Gone => rsx! {
            Told { name, detail: "", problem: words::GONE }
        },
        Strip::About | Strip::Kept(_) => rsx! {
            Told {
                name,
                detail: size,
                problem: if let Strip::Kept(why) = strip { why } else { "" },
                Button { says: "Delete", onclick: move |_| update(|s| s.window.ask()) }
            }
        },
    }
}

/// What is selected, or why nothing was done with it, and what can be.
#[component]
fn Told(name: String, detail: String, problem: &'static str, children: Element) -> Element {
    rsx! {
        div { class: "panel",
            div { class: "about",
                div { class: "title", "{name}" }
                if problem.is_empty() {
                    div { class: "detail", "{detail}" }
                } else {
                    div { class: "problem", role: "alert", "{problem}" }
                }
            }
            div { class: "choices", {children} }
        }
    }
}

/// A question, what comes of saying yes, and the answers.
#[component]
fn Question(asks: (String, &'static str), children: Element) -> Element {
    let (question, detail) = asks;
    rsx! {
        div { class: "panel", role: "alertdialog", "aria-label": "{question}",
            div { class: "about",
                div { class: "title", "{question}" }
                div { class: "detail", "{detail}" }
            }
            div { class: "choices", {children} }
        }
    }
}

#[component]
fn Deleted() -> Element {
    let Some(body) = state(|s| s.deleted.as_ref().map(|d| d.body())) else {
        return rsx! {};
    };
    rsx! {
        div { class: "main",
            Bar { path: state(|s| s.path()), deletes: false }
            match body {
                Body::Empty => rsx! {
                    div { class: "empty", div { "{words::NOTHING_DELETED}" } }
                },
                Body::Trouble(why) => rsx! {
                    div { class: "empty", role: "alert",
                        div { "{why}" }
                        TryAgain {}
                    }
                },
                Body::Rows => rsx! {
                    DeletedRows {}
                },
            }
            DeletedChosen {}
        }
    }
}

#[component]
fn DeletedRows() -> Element {
    let now = now();
    let Some((rows, end, chosen)) = state(|s| {
        let deleted = s.deleted.as_ref()?;
        let chosen = deleted.panel().map(|(file, _)| file.id.clone());
        Some((deleted.rows().to_vec(), deleted.end(), chosen))
    }) else {
        return rsx! {};
    };
    rsx! {
        div { class: "list deleted", role: "list",
            for file in rows {
                DeletedRow {
                    key: "{file.id}",
                    chosen: chosen.as_ref() == Some(&file.id),
                    ago: words::deleted(file.deleted, now),
                    left: words::left(file.expires, now),
                    file: file.clone(),
                }
            }
            Rest { end }
        }
    }
}

#[component]
fn DeletedRow(file: Rc<Kept>, ago: String, left: String, chosen: bool) -> Element {
    let id = file.id.clone();
    let (name, place) = (file.name(), file.place());
    let size = words::size(file.size);
    rsx! {
        div {
            class: if chosen { "row chosen" } else { "row" },
            role: "button",
            tabindex: "0",
            onclick: move |_| with_deleted(|d| d.press(&id)),
            Icon { shape: Shape::File }
            div { class: "name", "{name}" }
            div { class: "cell place", div { "{place}" } }
            div { class: "cell size", "{size}" }
            div { class: "cell ago", "{ago}" }
            div { class: "cell left", "{left}" }
        }
    }
}

/// The panel about the selected deleted file.
#[component]
fn DeletedChosen() -> Element {
    let Some((file, panel)) = state(|s| {
        let (file, panel) = s.deleted.as_ref()?.panel()?;
        Some((file.clone(), panel))
    }) else {
        return rsx! {};
    };
    rsx! {
        for file in [file] {
            DeletedAbout { key: "{file.id}", file: file.clone(), panel }
        }
    }
}

/// Do something with Recently deleted and paint what comes of it.
fn with_deleted(f: impl FnOnce(&mut deleted::Deleted)) {
    update(|s| {
        if let Some(deleted) = &mut s.deleted {
            f(deleted);
        }
    });
}

#[component]
fn DeletedAbout(file: Rc<Kept>, panel: Panel) -> Element {
    let name = file.name().to_owned();
    match panel {
        // `Cancel` is where `Delete now` was.
        Panel::Asking => rsx! {
            Question { asks: words::delete_now(&name),
                Button {
                    says: "Delete for good",
                    class: "destructive",
                    onclick: move |_| with_deleted(|d| d.delete_now(&Tree)),
                }
                Button { says: "Cancel", onclick: move |_| with_deleted(|d| d.cancel()) }
            }
        },
        Panel::Taken => rsx! {
            Question { asks: words::taken(&file.path),
                Button {
                    says: "Keep both",
                    class: "primary",
                    onclick: move |_| with_deleted(|d| d.keep_both(&Tree)),
                }
                Button { says: "Cancel", onclick: move |_| with_deleted(|d| d.cancel()) }
            }
        },
        Panel::Gone => rsx! {
            Told { name, detail: "", problem: words::GONE }
        },
        Panel::About | Panel::Failed(_) => rsx! {
            Told {
                name,
                detail: words::about_deleted(&file, now()),
                problem: if let Panel::Failed(why) = panel { why } else { "" },
                Button { says: "Put back", onclick: move |_| with_deleted(|d| d.put_back(&Tree)) }
                Button { says: "Delete now", onclick: move |_| with_deleted(|d| d.ask()) }
            }
        },
    }
}

#[component]
fn Button(
    says: &'static str,
    #[props(default)] class: &'static str,
    onclick: EventHandler<Event<MouseData>>,
) -> Element {
    rsx! {
        div {
            class: "button {class}",
            role: "button",
            tabindex: "0",
            onclick: move |event| onclick.call(event),
            div { "{says}" }
        }
    }
}

#[component]
fn TryAgain() -> Element {
    rsx! {
        Button { says: "Try again", class: "primary", onclick: more }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Folder,
    File,
    Arrow,
    // The four of the sidebar.
    Tray,
    Page,
    Picture,
    Bin,
}

impl Shape {
    /// Its lines, and in one theme's colours what fills them, what draws them and how wide.
    fn drawn(self, p: &Palette) -> (&'static str, &'static str, &'static str, &'static str) {
        let line = |d| (d, "none", p.accent, "1.6");
        match self {
            Shape::Folder => (
                "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
                p.accent,
                "none",
                "0",
            ),
            Shape::File => (
                "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5",
                p.raised,
                p.quiet,
                "1.5",
            ),
            Shape::Arrow => ("M9 6l6 6-6 6", "none", p.quiet, "2"),
            Shape::Tray => line(
                "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
            ),
            Shape::Page => line(
                "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5M9 13h6M9 17h6",
            ),
            Shape::Picture => line(
                "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM3 17l5-5 4 4 3-3 6 5M15 8.5h.01",
            ),
            Shape::Bin => line("M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5"),
        }
    }
}

// An icon's colours are written into it: a custom property does not resolve inside an SVG, and
// Blitz reads `currentColor` there only as it first lays the icon out, so one icon would keep its
// colours when the theme changed. Each is drawn for both themes, and the style sheet shows one.
#[component]
fn Icon(shape: Shape) -> Element {
    let size = if shape == Shape::Arrow {
        "arrow"
    } else {
        "icon"
    };
    rsx! {
        for (on , palette) in [("on-light", LIGHT), ("on-dark", DARK)] {
            for (d , fill , stroke , stroke_width) in [shape.drawn(&palette)] {
                svg { class: "{size} {on}", view_box: "0 0 24 24", "aria-hidden": "true",
                    path {
                        d,
                        fill,
                        stroke,
                        stroke_width,
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                    }
                }
            }
        }
    }
}
