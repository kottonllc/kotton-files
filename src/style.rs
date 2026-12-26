// SPDX-License-Identifier: AGPL-3.0-or-later
//! How the window is laid out. Every colour and length is a token's.

use crate::tokens;

/// The window's style sheet, whole.
pub fn css() -> String {
    format!(
        "{}\n{SHEET}\n{DARK}\n@media (max-width:{}px){{.when{{display:none}}}}",
        tokens::css(),
        tokens::NARROW
    )
}

// An icon is drawn once in each theme's colours, and only the window's theme shows its own.
const DARK: &str =
    "@media (prefers-color-scheme:dark){.on-light{display:none}.on-dark{display:block}}";

// A name is drawn with every space it has, since two files can differ by one. Where the whole of
// it is shown it wraps, and past a height it scrolls, so that no name pushes a button away.
// `.about` is a block because Blitz sizes a flex column by a child's height before its cap.
const SHEET: &str = "\
html,body{margin:0;width:100%;height:100%;background:var(--ground)}
.files{box-sizing:border-box;width:100%;height:100%;display:flex;flex-direction:column;\
overflow:hidden;font-family:var(--face);font-size:var(--text);font-weight:var(--weight);\
line-height:var(--leading);color:var(--ink);cursor:default}
.path{flex-shrink:0;box-sizing:border-box;min-height:var(--bar-height);\
max-height:var(--path-max);overflow-y:auto;\
padding:var(--gap) var(--pad);display:flex;flex-wrap:wrap;align-items:center;\
gap:var(--gap-small);border-bottom:var(--hair) solid var(--rule)}
.step{display:flex;align-items:center;gap:var(--gap-small)}
.crumb{max-width:var(--crumb-max);padding:var(--gap-small) var(--gap);\
border-radius:var(--radius);color:var(--quiet);cursor:pointer}
.crumb:hover{background:var(--hover)}
.here{color:var(--ink);font-weight:var(--weight-strong)}
.crumb,.name{overflow:hidden;text-overflow:ellipsis;white-space:pre}
.arrow{flex-shrink:0;width:var(--arrow);height:var(--arrow)}
.list{flex:1;min-height:0;overflow-y:auto;box-sizing:border-box;padding:var(--gap)}
.row{box-sizing:border-box;height:var(--row-height);padding:0 var(--gap-wide);display:flex;\
align-items:center;gap:var(--gap-wide);border-radius:var(--radius);cursor:pointer}
.row:hover{background:var(--hover)}
.chosen,.chosen:hover{background:var(--chosen)}
.icon{flex-shrink:0;width:var(--icon);height:var(--icon)}
.on-dark{display:none}
.name{flex:1;min-width:0;max-height:calc(1em * var(--leading))}
.size,.when{flex-shrink:0;text-align:right;white-space:nowrap;\
font-size:var(--text-small);color:var(--quiet)}
.size{width:var(--size-width)}
.when{width:var(--when-width)}
.more{justify-content:center;color:var(--accent);font-weight:var(--weight-strong)}
.said{flex:1;min-height:0;display:flex;flex-direction:column;align-items:center;\
justify-content:center;gap:var(--pad);padding:var(--pad);text-align:center;\
color:var(--quiet)}
.cut{display:flex;align-items:center;justify-content:center;gap:var(--gap-wide);\
padding:var(--gap-wide);color:var(--quiet)}
.strip{flex-shrink:0;box-sizing:border-box;min-height:var(--strip-height);\
padding:var(--gap-wide) var(--pad);display:flex;align-items:center;gap:var(--gap);\
background:var(--raised);border-top:var(--hair) solid var(--rule)}
.about{flex:1;min-width:0}
.about .name{font-weight:var(--weight-strong);white-space:pre-wrap;\
overflow-wrap:anywhere;max-height:var(--name-max);overflow-y:auto}
.fact{font-size:var(--text-small);color:var(--quiet)}
.why{font-size:var(--text-small);color:var(--danger)}
.button{flex-shrink:0;box-sizing:border-box;height:var(--button-height);\
min-width:var(--button-width);padding:0 var(--pad);display:flex;align-items:center;\
justify-content:center;border-radius:var(--radius);border:var(--hair) solid var(--rule);\
font-weight:var(--weight-strong);white-space:nowrap;cursor:pointer}
.button:hover{background:var(--hover)}
.go{background:var(--accent);border-color:var(--accent);color:var(--accent-ink)}
.go:hover{background:var(--accent-deep)}
.delete{color:var(--danger)}
.sure,.sure:hover{background:var(--danger);border-color:var(--danger);color:var(--danger-ink)}";
