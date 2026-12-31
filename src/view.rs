// SPDX-License-Identifier: AGPL-3.0-or-later
//! The window, drawn with the kit. What it shows is `screen`'s to decide.

use std::rc::Rc;
use std::time::Instant;

use kotton_sdk::_generated::kotton::app::surface::{DomEvent, InputEvent, KeyEvent, PointerKind};
use kotton_sdk::fs::OutsideState;
use kotton_sdk::look::{Palette, DARK, LIGHT};
use kotton_sdk::prelude::*;
use kotton_sdk::render::{
    commit_component, init_vdom, rerender, route_input, SurfaceRef, SurfaceSink,
};
use kotton_sdk::state::register_rerender;

use crate::across::Places;
use crate::choices::{Choice, Does};
use crate::deleted::Kept;
use crate::drives::Waiting;
use crate::outside::At;
use crate::rename::Renaming;
use crate::screen::{Foot, Go, Question, Screen, Side, Up};
use crate::store::{now, Tree};
use crate::tokens;
use crate::window::{Body, End, Entry};
use crate::words::{self, Line};

kotton_sdk::app_state!(Screen);

// Words in a flex box, such as a button, are in an element of their own. Blitz gives words that lie
// loose in one their colour once, and they would keep it when the theme changed.

/// Draw the window as Files starts, over the top of the first drive. What no first draw needs is
/// asked after it.
pub fn launch(surface: SurfaceRef) {
    mutate(|screen| _ = screen.look(&Tree, true));
    init_vdom(surface.clone(), Files);
    register_rerender(rerender);
    commit_component(&surface, Files);
    let mut changed = false;
    mutate(|screen| changed = screen.hear_cut_short(&Tree) | screen.read_waiting(&Tree));
    if changed {
        rerender();
    }
}

/// Answer something the person did. What is drawn leaves with the answer, so a click reads no more
/// than its own result takes.
pub fn input(surface: &dyn SurfaceSink, event: InputEvent) {
    let mut changed = false;
    // A click on nothing comes as a release.
    let is_click = match &event {
        InputEvent::Dom(dom) => !is_of_field(dom),
        InputEvent::Pointer(pointer) => pointer.kind == PointerKind::Release,
        _ => false,
    };
    match &event {
        // Nothing tells an app that a folder changed, so Files looks when the person turns to it.
        InputEvent::Focus => mutate(|screen| changed = screen.look_again(&Tree)),
        // The kit gives no listener a key.
        InputEvent::Key(key) if key.pressed && key.code == "Escape" => {
            mutate(|screen| changed = screen.escape());
        }
        InputEvent::Key(key) if key.pressed && key.code == "Tab" => {
            mutate(|screen| changed = screen.tab(key.modifiers.shift));
        }
        InputEvent::Dom(dom) if dom.event_type == "input" => {
            let name = dom.value.clone();
            mutate(|screen| changed = name.is_some_and(|name| screen.typed(name)));
        }
        InputEvent::Dom(dom) if dom.event_type == "blur" => {
            mutate(|screen| changed = screen.leave_name());
        }
        // The field has every key but the few that a line has no use for.
        InputEvent::Key(key) if key.pressed && state(|s| s.renaming().is_some()) => {
            if key.code == "Enter" && presses(key) {
                mutate(|screen| screen.rename(&Tree, Instant::now));
                changed = true;
            }
        }
        InputEvent::Key(key) if key.pressed && presses(key) => {
            if let Some(does) = state(|s| s.stop()) {
                mutate(|screen| screen.act(&Tree, does, Instant::now));
                changed = true;
            }
        }
        InputEvent::Pointer(pointer) if pointer.kind == PointerKind::Press => {
            mutate(|screen| changed = screen.pointed());
        }
        _ => {}
    }
    if changed {
        rerender();
    }
    route_input(surface, event);
    if is_click {
        let mut changed = false;
        mutate(|screen| changed = screen.after_click(&Tree));
        if changed {
            rerender();
        }
    }
}

/// Whether it is what the field of a name says, which no listener is called for.
fn is_of_field(dom: &DomEvent) -> bool {
    matches!(dom.event_type.as_str(), "input" | "blur")
}

/// Whether a key presses what the Tab key is on. With one of these held it is a shortcut.
fn presses(key: &KeyEvent) -> bool {
    let held = key.modifiers.ctrl || key.modifiers.alt || key.modifiers.meta;
    !held && matches!(key.code.as_str(), "Enter" | " ")
}

#[component]
pub fn Files() -> Element {
    rsx! {
        div { class: "screen",
            Sidebar {}
            if state(|s| s.deleted.is_some()) {
                Deleted {}
            } else if state(|s| s.has_nothing()) {
                div { class: "main",
                    if state(|s| s.waiting().is_empty()) {
                        div { class: "empty", div { "{words::NO_DRIVES}" } }
                    }
                }
            } else {
                Folder {}
            }
            if state(|s| s.up().is_some()) {
                // Over all but the menu, so that a click elsewhere takes it away and does no more.
                div { class: "behind", onclick: close, oncontextmenu: close }
            }
            if let Some(question) = state(|s| s.question()) {
                Ask { question }
            }
            if let Some(places) = state(|s| s.places()) {
                Pick { places }
            }
        }
    }
}

fn close(_: Event<MouseData>) {
    update(|s| s.close());
}

#[component]
fn Sidebar() -> Element {
    let (trash, drives): (Vec<Side>, Vec<Side>) = state(|s| {
        s.sidebar()
            .into_iter()
            .partition(|side| side.to == Go::Deleted)
    });
    rsx! {
        div { class: "sidebar", role: "navigation", "aria-label": "Places",
            div { class: "drives",
                for side in drives {
                    SideRow { key: "{side.to:?}", side: side.clone() }
                }
                for waiting in state(|s| s.waiting().to_vec()) {
                    WaitingRow { key: "{waiting.drive}", waiting: waiting.clone() }
                }
            }
            NewDrive {}
            for side in trash {
                SideRow { key: "{side.to:?}", side: side.clone() }
            }
        }
    }
}

/// A drive that is not added on this computer. A press asks for the card of Kotton's own that adds
/// it.
#[component]
fn WaitingRow(waiting: Waiting) -> Element {
    let Waiting {
        drive,
        name,
        keeper,
    } = waiting;
    let on = on_stop(Does::AddDrive(drive));
    let says = keeper.as_deref().map(words::hosted);
    let title = titled(&name, says.as_deref());
    rsx! {
        div {
            class: "side-row drive waiting{on}",
            role: "button",
            tabindex: "0",
            title,
            onclick: move |_| act(Does::AddDrive(drive)),
            Icon { shape: Shape::Waiting }
            Named { name, says }
        }
    }
}

/// What a row of the sidebar says when the pointer rests on it.
fn titled(name: &str, says: Option<&str>) -> String {
    says.map_or(name.to_owned(), |says| format!("{name}\n{says}"))
}

/// The name in a row of the sidebar, and what is said under it.
#[component]
fn Named(name: String, #[props(!optional)] says: Option<String>) -> Element {
    rsx! {
        div { class: "words",
            Name { name, ending: words::SHORT_ENDING }
            if let Some(says) = says {
                div { class: "under", "{says}" }
            }
        }
    }
}

/// What makes a drive, on a card of Kotton's own.
#[component]
fn NewDrive() -> Element {
    let on = on_stop(Does::NewDrive);
    rsx! {
        div {
            class: "side-row new{on}",
            role: "button",
            tabindex: "0",
            onclick: move |_| act(Does::NewDrive),
            Icon { shape: Shape::Plus }
            div { "New drive" }
        }
    }
}

/// The class of what the Tab key is on.
fn on_stop(does: Does) -> &'static str {
    match state(|s| s.stop()) {
        Some(stop) if stop == does => " stop",
        _ => "",
    }
}

#[component]
fn SideRow(side: Side) -> Element {
    let Side {
        name,
        says,
        away,
        to,
        here,
    } = side;
    let kind = if to == Go::Deleted { "last" } else { "drive" };
    let shape = Shape::of(&to, away);
    let chosen = if here { " chosen" } else { "" };
    let title = titled(&name, says.as_deref());
    rsx! {
        div {
            class: "side-row {kind}{chosen}",
            role: "button",
            tabindex: "0",
            title,
            "aria-current": if here { "page" } else { "false" },
            onclick: move |_| update(|s| s.go(&Tree, &to)),
            Icon { shape }
            Named { name, says }
        }
    }
}

#[component]
fn Folder() -> Element {
    let (folder, body) = state(|s| (s.window.folder().to_owned(), s.window.body()));
    let key = state(|s| s.window.dir().row(&folder));
    // The path and the list are each a list of one, keyed by the drive and the folder, so that both
    // are new elements in each folder and start at their tops.
    rsx! {
        div { class: "main",
            for (key , path) in [(key.clone(), state(|s| s.path()))] {
                Bar { key: "{key}", path, deletes: !folder.is_empty() }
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
                    for key in [key] {
                        Rows { key: "{key}" }
                    }
                },
            }
            Bottom {}
        }
    }
}

/// Where the person is, each step a way back, what Kotton says of the drive, and what can be done
/// with the folder there.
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
                            title: "{name}",
                            onclick: move |_| update(|s| s.go(&Tree, &to)),
                            Name { name: name.clone(), ending: words::SHORT_ENDING }
                        }
                    }
                }
            }
            if state(|s| s.deleted.is_none()) {
                div { class: "choices",
                    if state(|s| s.has_settings()) {
                        Button {
                            says: "Drive settings",
                            class: on_stop(Does::DriveSettings),
                            onclick: move |_| act(Does::DriveSettings),
                        }
                    }
                    if state(|s| s.makes_folders()) {
                        Button {
                            says: words::NEW_FOLDER,
                            class: on_stop(Does::NewFolder),
                            onclick: move |_| act(Does::NewFolder),
                        }
                    }
                    if state(|s| s.imports()) {
                        Button { says: "Import", onclick: move |_| act(Does::Import) }
                    }
                    if deletes {
                        Button { says: "Delete folder", onclick: move |_| act(Does::AskFolder) }
                    }
                }
            }
        }
    }
}

#[component]
fn Rows() -> Element {
    let now = now();
    let (rows, end) = state(|s| (s.window.rows().to_vec(), s.window.end()));
    let chosen = state(|s| s.window.chosen().map(|(e, _)| e.path.clone()));
    let renaming = state(|s| s.renaming().cloned());
    rsx! {
        div { class: "list", role: "list",
            for entry in rows {
                Row {
                    key: "{entry.path}",
                    chosen: chosen.as_ref() == Some(&entry.path),
                    outside: state(|s| s.stands_outside(&entry.path)),
                    renaming: renaming.clone().filter(|r| r.at.path == entry.path),
                    when: entry.modified.map(|at| words::when(at, now)).unwrap_or_default(),
                    entry: entry.clone(),
                }
            }
            Rest { end }
        }
    }
}

/// What follows the last row, of a list or of the `places` in the picker, which Tab reaches.
#[component]
fn Rest(end: End, #[props(default)] places: bool) -> Element {
    let on = if places { on_stop(Does::More) } else { "" };
    match end {
        End::All => rsx! {},
        End::More => rsx! {
            div {
                class: "row more{on}",
                role: "button",
                tabindex: "0",
                onclick: more,
                div { "Show more" }
            }
        },
        End::Trouble(why) => rsx! {
            div { class: "cut", role: "alert",
                div { "{why}" }
                TryAgain { on }
            }
        },
    }
}

fn more(_: Event<MouseData>) {
    update(|s| s.more(&Tree));
}

#[component]
fn Row(
    entry: Rc<Entry>,
    when: String,
    chosen: bool,
    #[props(!optional)] outside: Option<OutsideState>,
    #[props(!optional)] renaming: Option<Renaming>,
) -> Element {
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
    let class = match chosen {
        _ if renaming.is_some() => "row chosen renaming",
        true if entry.is_dir && state(|s| s.is_held(&entry.path)) => "row held",
        true => "row chosen",
        false => "row",
    };
    let (path, id) = (entry.path.clone(), entry.path.clone());
    rsx! {
        div {
            class,
            role: "button",
            tabindex: "0",
            title: "{name}",
            onclick: move |_| update(|s| s.click(&Tree, &path, Instant::now)),
            oncontextmenu: move |event| open_menu(&id, &event),
            Icon { shape }
            if let Some(renaming) = &renaming {
                Field { was: renaming.was() }
            } else {
                Name { name: name.clone() }
            }
            match outside {
                Some(OutsideState::Asking) => rsx! {
                    div { class: "cell outside", "aria-label": words::ASKING,
                        Icon { shape: Shape::Outside }
                        div { class: "says", "{words::ASKING}" }
                    }
                },
                Some(OutsideState::Saving) => rsx! {
                    div { class: "cell", "{words::SAVING}" }
                },
                Some(OutsideState::Open) => rsx! {
                    div { class: "mark", role: "img", "aria-label": words::OPEN,
                        Icon { shape: Shape::Pencil }
                    }
                },
                _ => rsx! {},
            }
            // In place of the size and the time, so that the row is as tall as it was.
            if let Some(why) = renaming.as_ref().and_then(Renaming::refused) {
                div { class: "detail refused", role: "alert", title: "{why}",
                    Name { name: "{why}", ending: words::SHORT_ENDING }
                }
            } else {
                div { class: "cell size", "{size}" }
                div { class: "cell when", "{when}" }
            }
            Actions { row: entry.path.clone() }
        }
    }
}

/// The name of a row as a field, which has the keys as it is drawn, with all of the name selected.
/// What is typed in it is told as raw events, and `value` stays the name it started with: one
/// written later could undo a key. It listens for `blur`, since Kotton tells that to no other.
#[component]
fn Field(was: String) -> Element {
    rsx! {
        // A click in it is the field's and not the row's.
        div {
            class: "field",
            onclick: move |event| event.stop_propagation(),
            oncontextmenu: move |event| event.stop_propagation(),
            input {
                value: "{was}",
                autofocus: true,
                "aria-label": "Name",
                onblur: |_| {},
            }
        }
    }
}

/// The name of a file, a folder or a drive, or why a row has no new one. One with no
/// room is cut in the middle, so that the last `ending` characters are in view.
///
/// The renderer draws no mark where words are cut, and nothing tells an app what fits. So the name
/// is there twice, in a box one line tall: the cut one can shrink to nothing, and the whole one
/// stands beside it where it fits. Where it does not it goes to a second line, out of sight, and
/// the cut one has the first to itself. Its start wraps at any letter for the same reason: the one
/// that does not fit is on a line out of sight, and none is cut through.
#[component]
fn Name(name: String, #[props(default = words::ENDING)] ending: usize) -> Element {
    rsx! {
        div { class: "name",
            if let Some((start, ending)) = words::halves(&name, ending) {
                div { class: "cut-name", "aria-hidden": "true",
                    div { class: "start", "{start}" }
                    div { "…{ending}" }
                }
            }
            div { class: "whole", "{name}" }
        }
    }
}

fn open_menu(row: &str, event: &Event<MouseData>) {
    let y = event.client_coordinates().y;
    update(|s| s.menu(row, y));
}

/// The three dots at the end of a row, and under them its menu while that is up.
#[component]
fn Actions(row: String) -> Element {
    let up = state(|s| s.menu_of(&row).map(|y| (y, s.offers())));
    let class = if up.is_some() { "dots open" } else { "dots" };
    rsx! {
        div {
            class,
            role: "button",
            tabindex: "0",
            "aria-label": "Actions",
            "aria-haspopup": "menu",
            // The click is the dots' and not the row's.
            onclick: move |event| {
                event.stop_propagation();
                open_menu(&row, &event);
            },
            Icon { shape: Shape::Dots }
        }
        if let Some((y, items)) = up {
            Menu { y, items }
        }
    }
}

#[component]
fn Menu(y: f64, items: Vec<Choice>) -> Element {
    let lines = items.iter().filter(|item| item.apart).count() as u32;
    let strips = state(|s| s.foot().strips());
    let top = tokens::menu_top(y, items.len() as u32, lines, strips);
    rsx! {
        div {
            class: "menu",
            role: "menu",
            style: top,
            onclick: move |event| event.stop_propagation(),
            for Choice { says , class , does , apart } in items {
                if apart {
                    div { class: "apart", role: "separator" }
                }
                div {
                    key: "{says}",
                    class: "item {class}",
                    role: "menuitem",
                    onclick: move |_| act(does),
                    div { "{says}" }
                }
            }
        }
    }
}

/// What is said at the bottom of the window. With nothing to say there is nothing there.
#[component]
fn Bottom() -> Element {
    let Foot { lines, open, stops } = state(|s| s.foot());
    rsx! {
        for (i , (line , done)) in lines.into_iter().enumerate() {
            Said { key: "{i}", line, done, stops: stops && i == 0 }
        }
        if !open.is_empty() {
            OpenFiles { files: open }
        }
    }
}

#[component]
fn Said(line: Line, done: bool, stops: bool) -> Element {
    let Line {
        says,
        more,
        problem,
        of,
    } = line;
    let is_name = of.as_ref().map(|at| words::last(&at.path)) == Some(says.as_str());
    let is_open = is_name && more == words::IS_OPEN;
    let class = match (is_open, problem) {
        (true, _) => "what",
        (false, true) => "long problem",
        (false, false) => "long",
    };
    rsx! {
        div { class: "strip", role: if problem { "alert" } else { "status" },
            if !says.is_empty() {
                div { class: if is_name { "file" } else { "long says" }, "{says}" }
            }
            if !more.is_empty() {
                div { class, "{more}" }
            }
            if done {
                if let Some(at) = of {
                    if let Some(drive) = state(|s| s.name_among(at.dir)) {
                        div { "·" }
                        div { class: "in", "{drive}" }
                    }
                    div { "·" }
                    DoneEditing { at }
                }
            }
            if stops {
                div {
                    class: "act{on_stop(Does::StopTransfer)}",
                    role: "button",
                    tabindex: "0",
                    onclick: move |_| act(Does::StopTransfer),
                    div { "Cancel" }
                }
            }
        }
    }
}

#[component]
fn DoneEditing(at: At) -> Element {
    rsx! {
        div {
            class: "act",
            role: "button",
            tabindex: "0",
            onclick: move |_| update(|s| s.done(&Tree, &at)),
            div { "Done editing" }
        }
    }
}

/// How many files are open in another program, and each of them once that is chosen.
#[component]
fn OpenFiles(files: Vec<At>) -> Element {
    let is_up = state(|s| s.up() == Some(&Up::Open));
    let count = words::open_count(files.len());
    rsx! {
        div { class: "strip", role: "status",
            div {
                class: if is_up { "act count open" } else { "act count" },
                role: "button",
                tabindex: "0",
                "aria-expanded": if is_up { "true" } else { "false" },
                onclick: move |_| update(|s| s.show_open()),
                div { "{count}" }
                Icon { shape: Shape::Up }
            }
            if is_up {
                div { class: "files", role: "group", "aria-label": words::OPEN,
                    for at in files {
                        div { key: "{at.dir.row(&at.path)}", class: "item", title: "{at.path}",
                            Icon { shape: Shape::File }
                            Name { name: words::last(&at.path) }
                            if let Some(drive) = state(|s| s.name_among(at.dir)) {
                                div { class: "cell in", "{drive}" }
                            }
                            DoneEditing { at: at.clone() }
                        }
                    }
                }
            }
        }
    }
}

/// A question in the middle of the window, over all of it, what comes of saying yes, and the
/// answers. A click outside it says no.
#[component]
fn Ask(question: Question) -> Element {
    let Question {
        asks,
        says,
        answers,
    } = question;
    rsx! {
        div { class: "scrim", onclick: move |_| act(Does::Cancel),
            div {
                class: "ask",
                role: "alertdialog",
                "aria-modal": "true",
                "aria-label": "{asks}",
                onclick: move |event| event.stop_propagation(),
                div { class: "title", "{asks}" }
                div { class: "detail", "{says}" }
                div { class: "choices",
                    for Choice { says , class , does , .. } in answers {
                        Button { key: "{says}", says, class, onclick: move |_| act(does) }
                    }
                }
            }
        }
    }
}

/// The picker of where in another drive a thing goes. A click outside it says no.
#[component]
fn Pick(places: Places) -> Element {
    let Places {
        asks,
        at,
        open,
        rows,
        end,
        answers,
    } = places;
    rsx! {
        div { class: "scrim", onclick: move |_| act(Does::Cancel),
            div {
                class: "ask pick",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "{asks}",
                onclick: move |event| event.stop_propagation(),
                div { class: "title", "{asks}" }
                div { class: "places",
                    if let Some(open) = open {
                        PlaceRow { shape: Shape::Back, name: open, does: Does::Back }
                    }
                    for at in [at] {
                        // Keyed by the place, so that each list starts at its top.
                        div { key: "{at}", class: "list", role: "list",
                            for (i , Side { name , away , to , .. }) in rows.iter().cloned().enumerate() {
                                PlaceRow { key: "{to:?}", shape: Shape::of(&to, away), name, does: Does::Into(i) }
                            }
                            Rest { end, places: true }
                        }
                    }
                }
                div { class: "choices",
                    for Choice { says , class , does , .. } in answers {
                        Button {
                            key: "{says}",
                            says,
                            class: format!("{class}{}", on_stop(does)),
                            onclick: move |_| act(does),
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn PlaceRow(shape: Shape, name: String, does: Does) -> Element {
    let back = if does == Does::Back { " back" } else { "" };
    rsx! {
        div {
            class: "row{back}{on_stop(does)}",
            role: "button",
            tabindex: "0",
            title: "{name}",
            onclick: move |_| act(does),
            Icon { shape }
            Name { name: name.clone() }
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
            Bottom {}
        }
    }
}

#[component]
fn DeletedRows() -> Element {
    let now = now();
    let Some((rows, end, chosen)) = state(|s| {
        let deleted = s.deleted.as_ref()?;
        let chosen = deleted.picked().map(|(file, _)| file.row());
        Some((deleted.rows().to_vec(), deleted.end(), chosen))
    }) else {
        return rsx! {};
    };
    rsx! {
        div { class: "list deleted", role: "list",
            for file in rows {
                DeletedRow {
                    key: "{file.row()}",
                    chosen: chosen.as_ref() == Some(&file.row()),
                    drive: state(|s| s.name_among(file.dir)),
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
fn DeletedRow(
    file: Rc<Kept>,
    #[props(!optional)] drive: Option<String>,
    ago: String,
    left: String,
    chosen: bool,
) -> Element {
    let (id, row) = (file.row(), file.row());
    let (name, place) = (file.name(), words::short_place(file.place()));
    let size = words::size(file.size);
    rsx! {
        div {
            class: if chosen { "row chosen" } else { "row" },
            role: "button",
            tabindex: "0",
            title: "{name}",
            onclick: move |_| update(|s| s.press(&Tree, &id)),
            oncontextmenu: move |event| open_menu(&row, &event),
            Icon { shape: Shape::File }
            Name { name }
            if let Some(drive) = drive {
                div { class: "cell from", title: "{drive}", "{words::cut(&drive)}" }
            }
            div { class: "cell place", title: "{file.place()}", "{place}" }
            div { class: "cell size", "{size}" }
            div { class: "cell ago", "{ago}" }
            div { class: "cell left", "{left}" }
            Actions { row: file.row() }
        }
    }
}

fn act(does: Does) {
    update(|s| s.act(&Tree, does, Instant::now));
}

#[component]
fn Button(
    says: &'static str,
    #[props(default, into)] class: String,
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
fn TryAgain(#[props(default)] on: &'static str) -> Element {
    rsx! {
        Button { says: "Try again", class: "primary{on}", onclick: more }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Folder,
    File,
    Arrow,
    Back,
    /// Asked to be opened in another program, and open there.
    Outside,
    Pencil,
    Dots,
    Up,
    // Those of the sidebar: a drive this device keeps, one kept elsewhere, one that waits to be
    // added, a new one, and Trash.
    Drive,
    Drives,
    Waiting,
    Plus,
    Bin,
}

impl Shape {
    /// That of somewhere a click leads, and for a drive whether it is kept `away`.
    fn of(to: &Go, away: bool) -> Shape {
        match (to, away) {
            (Go::Deleted, _) => Shape::Bin,
            (Go::Folder(_), _) => Shape::Folder,
            (Go::Drive(_), true) => Shape::Drives,
            (Go::Drive(_), false) => Shape::Drive,
        }
    }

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
            Shape::Back => ("M15 6l-6 6 6 6", "none", p.quiet, "2"),
            Shape::Outside => (
                "M14 4h6v6M20 4l-9 9M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4",
                "none",
                p.quiet,
                "2",
            ),
            Shape::Pencil => ("M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4", "none", p.quiet, "1.8"),
            Shape::Dots => ("M6 12h.01M12 12h.01M18 12h.01", "none", p.quiet, "2.6"),
            Shape::Up => ("M6 15l6-6 6 6", "none", p.accent, "2.2"),
            Shape::Drive => line(
                "M5 7h14a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2zM7 14h6M17 14h.01",
            ),
            Shape::Drives => line(
                "M8 13H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v3M10 10h9a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2z",
            ),
            Shape::Waiting => {
                let (d, fill, _, width) = Shape::Drives.drawn(p);
                (d, fill, p.quiet, width)
            }
            Shape::Plus => line("M12 5v14M5 12h14"),
            Shape::Bin => line("M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5"),
        }
    }
}

// An icon's colours are written into it: a custom property does not resolve inside an SVG, and
// Blitz reads `currentColor` there only as it first lays the icon out, so one icon would keep its
// colours when the theme changed. Each is drawn for both themes, and the style sheet shows one.
#[component]
fn Icon(shape: Shape) -> Element {
    let size = match shape {
        Shape::Arrow | Shape::Outside | Shape::Up => "arrow",
        Shape::Pencil => "mark",
        _ => "icon",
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
