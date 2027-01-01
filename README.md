# kotton-files

Files, Kotton's first app: a plain file explorer over what a person keeps. It is a
WebAssembly component built with the [app kit](https://github.com/kottonllc/kotton-sdk), and
runs in Kotton's sandbox on its owner's machine. It has not yet run under a daemon and a real
store: its tests run against a stand-in for one.

## What it does

- It opens on the top of the person's first drive and lists a folder: folders first, then files, by
  name. A file shows its size and a folder shows none. Each shows when it was changed, except
  where there is no room for it beside a name.
- A sidebar has a row for each of the person's drives, in the order Kotton gives them, and one for
  Trash, and marks where the person is. Under a drive's name is where it is: `Only on this
  computer`, or `Hosted by` the name of the computer that hosts it. A window at most 560 pixels wide
  has the sidebar along its top, with the names alone. With no drive added there are the drives that
  wait, New drive and Trash, and where none waits the window says `No drives yet.`
- Under those drives is a quieter row for each drive of the person's that is not added on this
  computer, with its name and `Hosted by` the name of its keeper where Kotton gives one. A click on
  it asks Kotton for its own card that adds the drive, and nothing else. Files is told nothing of
  the card. Once Kotton says that the drives changed, a drive that was added is a row as any other.
  Kotton is asked which these are as Files starts, after the first draw is made without them, and
  then whenever it is asked for the drives. It shows that draw only once Files has started, so an
  answer that is slow holds the window back. An ask that is not taken says nothing, and the row
  stays.
- New drive, under the drives, asks Kotton for its own card to make a drive on, and Drive settings,
  beside the path in a drive, whether this computer or a host keeps it, for its card of that drive,
  which is where a drive that a host keeps is ejected. Files gives Kotton nothing with either and is
  told nothing of the card. A new name is shown once Kotton says that the drives changed. The one
  drive that is new at the first such word after New drive is opened, unless something in the window
  was pressed since. A drive made in any other way is a row, and the window stays where it was. An
  ask that is not taken is said at the bottom of the window. The Tab key goes between the drives
  that are not added, those two, New folder and the Cancel of a move or a copy to another drive, and
  in the picker of one through all that can be pressed. Enter or Space presses the one it is on.
- A click on a drive opens its top folder, and its name is above the list. Where Kotton cannot say
  what a drive is, its row has the name `Drive`, and its place in the order where there are more of
  those, and nothing is said of it.
- Everything is done in the drive it is shown in. When Kotton says that the drives changed, and when
  the window gains focus, Files asks which there are and what each is. The open drive stays open,
  also under a new name, and where it is gone the first is shown. Files keeps the directory of each
  drive it was given, so nothing asked of one can go to another.
- A click on a folder opens it, and a click on a row within half a second after does nothing, so a
  double click opens that folder alone. The row above the list shows where the person is, and a
  click on any part of it goes there, or lists the open folder again.
- A click on a file selects it, and a second one on it within half a second asks to open it
  externally, as Open externally… in its menu does. That is timed from when each click reaches
  Files. Of a kind that Kotton does not open externally it says so, without asking Kotton, and its
  menu has no Open externally…. Every row ends in three dots, shown on the row under the pointer and
  on the selected one, which open a small menu of all that can be done with it: Rename…, Open
  externally…, Export…, Move to…, Copy to… and Delete for a file, Rename…, Move to…, Copy to… and
  Delete for a folder, Put back and Delete in Trash. A right click on a row opens the same menu,
  where Kotton's window passes one on. The menu goes over its row where there is no room under it. A
  click elsewhere or Escape takes it away.
- Rename… makes the name in the row a field that holds the whole of it, selected. It is offered in a
  drive that Files may write in, and not for a file that is open externally or asked about, nor for a
  folder that holds one. Enter gives the row the name that was typed, reads the folder again and
  selects the row. Escape puts the row back as it was, and so does a click elsewhere, or the window
  losing the keys: neither gives it the name. Enter with the name empty or as it was changes nothing.
  Where Kotton does not take a name the row says why, beside the field and in place of the size and
  the time, until the name is changed. It is one line, cut where it is long, and the row stays as tall
  as any other. Where the name is not why, the folder is read again. One row is renamed at a time, and
  another menu, another folder or drive, or a row that is gone ends it.
- Delete asks once, in the middle of the window, and says that what is deleted stays in Trash for
  30 days. A folder goes with everything in it. An open folder has Delete folder beside its path,
  which asks the same. Escape and a click outside the question say no.
- New folder, beside Import in a drive that Files may write in, makes a folder in the open one and
  selects it. Nothing asks for a name: it is `New folder`, or the first of `New folder (2)` to `New
  folder (100)` that is free. Another press within half a second of the last makes none, so a double
  click makes one. A folder that is not made is said at the bottom of the window. The list does not
  scroll to the new row, since an app cannot scroll one.
- Import, beside the path of any folder, opens the computer's own dialog, and the files the person
  picks there are copied into the open folder. One import or export is at a time, whichever drive it
  is of, and how it goes is said in all of them. Export… saves a copy of a file into a folder the
  person picks the same way. A name that is taken is kept, and the file that comes is `name (2)`.
  Files is never told where on the computer that was.
- Move to… and Copy to… take a file, or a folder with everything in it, to another drive. They are
  offered while there is another that Files may write in and no files are being copied, and Move to…
  only from a drive that it may write in, and not for a file that is open externally. Either opens a
  picker in the middle of the window: the other drives, then the folders of the one that is opened,
  each read as it is opened, and a row that goes back. Move here or Copy here asks Kotton, which
  does the work, and takes a click only once what is open has been there for half a second. The
  bottom of the window says what is going where, with Cancel, and then how it ended. What moved
  leaves its row, and the window stays where it was. A folder of which some files were left out is
  said to be so, and not to be moved. How many files of a folder are left is read each time Kotton
  says that the transfer changed, which it does as they go.
- What Files has to say is at the bottom of the window: a line for each thing, one above another,
  which wraps where it is long. With nothing to say there is none. It says how many files are being
  copied, and then how it ended, until the next click on anything else: how many came, each that was
  left out and why, or that it was cut short, which is said when Files next starts. While files are
  being copied it offers no other Import or Export. It says why a file could not be deleted or put
  back, and that a selected file is no longer there.
- Open externally… asks that the file be opened in the computer's own program for its kind. Kotton
  asks the person first, on a card of its own. While it asks, the row of the file says `Waiting for
  your answer`. While the file is open its row has a small pencil, or `Saving…` in its place while a
  save from the other program comes in, and a line at the bottom names it and offers Done editing,
  since no computer says when a program is done with a file. With more than one open it counts them,
  in all drives, and lists them when it is chosen, each with its own Done editing. Where there is
  more than one drive it says which each is in. Once a file is closed the list is read again. At the
  bottom too, once and until the next click, Files says why a file was not opened or a save did not
  come back, that the earlier version is in Trash, under which other name an edit was saved where
  the file had changed here meanwhile, and, once it is closed, that later saves in the other program
  won't come back. Where a program still uses the copy after Done editing, it says so while the file
  is selected. Where a lock, or Kotton quitting or stopping, closed an open file, Files says so once
  when it next starts, naming no file, until the next click.
- To delete a file that is open externally, or a folder that holds one, asks once and says that
  later saves won't come back. Files then ends each as Done editing does, and deletes only when
  Kotton says that every one of them is closed, with no trouble and no edit kept under another name.
  Anything else ends that delete at once: a new trouble while a file is still open, a copy that a
  program still holds, a file Kotton says nothing of, or an end that is refused. Then nothing is
  deleted, Files says so, and a file that closes later is not deleted for it. One delete waits at a
  time, and another is not asked until it is over. While Kotton asks about a file, that is to be
  answered first.
- Trash is one list of the files that are kept in every drive, newest first: name, its drive where
  there is more than one, the folder it was in, size, when it was deleted and how many days are
  left, a part of a day counted as one. A folder is there as the files that were in it. A narrow
  window leaves out the size, and then the day and, beside the name of a drive, the folder. Put back
  returns a file to where it was in the drive it was deleted from. Where something else is now
  there, Files says so and offers to keep both, the returned one under a second name such as `letter
  (2).pdf`, of which it tries twenty. Delete asks first, and there is no way back from it.
- A button that confirms, which is Delete, Keep both, Move here or Copy here, answers only once its
  question has been there for half a second. A click on it before that does nothing, so a double
  click does not confirm within half a second. Cancel answers at once.
- Trash is there only where the whole of a drive is Files' to see. Kotton answers for no less, and
  where that is so of no drive the sidebar has no such row.
- A name is shown with every space it has. A long one is cut in the middle at a letter, in its row,
  in the path and in the sidebar, so that its ending is in view, and each carries the whole of it as
  its `title`, for a window that shows one.
- A long folder is drawn 200 rows at a time, with `Show more` under them, and read from the
  store at most 1024 entries at a time. The store gives a folder in the order of its names'
  bytes, so in a folder of more than 1024 entries one read later can sort above rows already
  drawn, and a press of `Show more` can add more than 200 rows.
- A folder that cannot be read says so, with a way to try again.
- To select a file, to open or close a menu, and to ask or cancel a question read nothing. An action
  reads only what it changes: to open a folder lists that, to open a drive lists its top, to open
  Trash lists what was deleted in each drive, and to delete a file or put one back takes its row
  away and lists nothing. To make a folder, or to rename a row, lists the open one again, at least
  as far as the new row. When Kotton says that a transfer or a file open externally changed, Files
  reads how that stands, and the list on show if an import is over, a save came back or a file was
  closed. Kotton says that of an open file only to the start of Files that asked for it, so while
  one from before is open, or a delete waits, each click asks how the open files stand. Kotton draws
  nothing of an answer to a click until Files has given all of it, so a folder that is slow to list
  shows nothing while it is read.
- A file that another device adds or deletes is listed or gone when its folder is next read: when
  the person goes to it, also by its own name in the path, on those words from Kotton, and when the
  window gains focus, which Kotton does not yet tell an app. Then the rows drawn, the selection and
  the place scrolled to are kept, and a selected file that left is said to be gone. A row that
  appears above the ones in sight moves them down by its height. This asks for one page where the
  folder has fewer than 1024 entries, and otherwise for as many as hold what was read.
- It is dark in a window whose `prefers-color-scheme` is dark and light in any other, and
  changes with it.

A file's change reads as how long ago for a week, and then as a date in UTC, because nothing
tells an app where the person is.

## What it does not do

- Move or copy a folder or a file within its drive.
- Select only the part of a name before its ending as Rename… begins. A field has all of it selected.
- Show that it is working while a name is being changed. Kotton draws nothing of an answer to a key
  until Files has given all of it, so the field stays as it was until the row has its new name.
- Put back or delete for good more than one file at a time.
- Show what is in a file, or say which program one is opened in.
- Bring in a folder, or export one, or export more than one file at a time.
- Show how far a file is, or stop an import or an export. Closing the window ends it: the files
  already copied stay, and the one in flight is not kept.
- Make, rename or change a drive by itself.
- Share or search.
- Reach anything by the keyboard but a drive that is not added, New drive, Drive settings, New
  folder, the picker, the field of a name and the Cancel of a move or a copy, so no menu. The
  compositor gives an app's window the keys, and no element in it but a text field the focus.
- See a change to the folder by itself. The contract tells an app of no change to its files,
  and the compositor sends no focus event, so the list waits for a click or a key.
- Show the dark theme under a compositor that leaves every window's `prefers-color-scheme` at
  light. The one it has does.

## What it may reach

`manifest.toml` asks to read and write the whole of every drive of the person's, and nothing else.
Writing is what deleting a file, making a folder and renaming either take.

| Path | What it is |
|---|---|
| `manifest.toml` | what the app is and what it asks for |
| `src/tokens.rs` | the lengths that are only Files', what lies under a menu and a question, and where a menu goes; the colours, the text sizes and the rest are the kit's `look` |
| `src/style.rs` | the layout beyond the kit's |
| `src/drives.rs` | what each drive is, and how one held before is found among those read again |
| `src/screen.rs` | the sidebar, which of the next two the window shows, the menu, the question and the line at the bottom |
| `src/window.rs`, `src/deleted.rs` | a folder and Trash: what each shows, and what each click does |
| `src/outside.rs` | the files open in another program: what Kotton says of each, and what is told of it |
| `src/across.rs` | the picker of another drive, and what is known of what was sent to one |
| `src/rename.rs` | the row that is being renamed, and why a name was not taken |
| `src/choices.rs` | what each menu offers, the answers to a question, and how long one waits for a yes |
| `src/words.rs` | sizes, dates and sentences |
| `src/view.rs`, `src/store.rs`, `src/app.rs` | the window, the files and the exports, through the kit |
| `src/tests.rs`, `src/tests/` | the tests, and the files the window is drawn over in them |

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
