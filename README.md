# kotton-files

Files, Kotton's first app: a plain file explorer over what a person keeps. It is a
WebAssembly component built with the [app kit](https://github.com/kottonllc/kotton-sdk), and
runs in Kotton's sandbox on its owner's machine. It has not yet run under a daemon and a real
store: its tests run against a stand-in for one.

## What it does

- It opens on the top of the person's files and lists a folder: folders first, then files, by
  name. A file shows its size and a folder shows none. Each shows when it was changed, except
  in a window at most 480 pixels wide, where the date gives its room to the name.
- A click on a folder opens it. The row above the list shows where the person is, and a click
  on any part of it goes there, or lists the open folder again.
- A click on a file selects it, and a strip names it and offers Delete. Delete asks once. A
  file that cannot be deleted says why, and one that is no longer there loses its row.
- A name is shown with every space it has. A long one is cut off in its row, and the strip shows
  the whole of it, scrolling past a few lines.
- A long folder is drawn 200 rows at a time, with `Show more` under them, and read from the
  store at most 1024 entries at a time. The store gives a folder in the order of its names'
  bytes, so in a folder of more than 1024 entries one read later can sort above rows already
  drawn, and a press of `Show more` can add more than 200 rows.
- A folder that cannot be read says so, with a way to try again.
- The folder on show is read again after each click or key in the window, and when the window
  gains focus, so a file that appeared or left is listed or gone. The rows drawn, the selection
  and the place scrolled to are kept, and a selected file that left is said to be gone. A row
  that appears above the ones in sight moves them down by its height. This asks for one page where the folder has fewer than 1024 entries, and otherwise for as many as
  hold what was read.
- It is dark in a window whose `prefers-color-scheme` is dark and light in any other, and
  changes with it.

A file's change reads as how long ago for a week, and then as a date in UTC, because nothing
tells an app where the person is.

## What it does not do

- Make or rename a folder, rename or move a file, or delete a folder. The contract has no
  rename and no folder delete, and an app's window has no text field.
- Open a file, bring files in from the computer, or take them out.
- Share or search.
- See a change to the folder by itself. The contract tells an app of no change to its files,
  and the compositor sends no focus event, so the list waits for a click or a key.
- Show the dark theme under a compositor that leaves every window's `prefers-color-scheme` at
  light. The one it has does.

## What it may reach

`manifest.toml` asks to read and write the person's whole tree, and nothing else. Writing is
what deleting a file takes.

| Path | What it is |
|---|---|
| `manifest.toml` | what the app is and what it asks for |
| `src/tokens.rs` | every colour in both themes, length and type size |
| `src/style.rs` | the layout |
| `src/window.rs` | what the window shows, and what each click does |
| `src/words.rs` | sizes, dates and sentences |
| `src/view.rs`, `src/store.rs`, `src/app.rs` | the window, the files and the exports, through the kit |

## Checks

`just lint` runs every check but the sign-off, which its own workflow holds: the text rules,
formatting, clippy for this machine and for `wasm32-wasip2`, the tests, and the release build
with the check that it is a component and that, of Kotton's own interfaces, it reaches only the
person's files and its own window. The check also prints the standard WASI interfaces the
component imports, and does not judge them. `just build` runs the last alone. The component is
`target/wasm32-wasip2/release/app.wasm`. `rust-toolchain.toml` names the compiler, and
`cargo install just --locked --version 1.60.0` installs `just`.

## Contributing

Contributions follow kottonllc/kotton's
[CONTRIBUTING.md](https://github.com/kottonllc/kotton/blob/main/CONTRIBUTING.md), and every
commit is signed off by its author.

## Licence

AGPL-3.0-or-later. See [LICENSE](LICENSE).
