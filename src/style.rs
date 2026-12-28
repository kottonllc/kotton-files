// SPDX-License-Identifier: AGPL-3.0-or-later
//! How the window is laid out, beyond the look Kotton's screens share. Every colour and length
//! is a token's, the kit's or Files' own.

use kotton_sdk::look;

use crate::tokens;

/// Files' own rules, which follow the kit's.
pub fn css() -> String {
    // Beside the sidebar a list is narrower than its window by that much.
    let beside = look::SIDEBAR + tokens::NO_WHEN;
    format!(
        "{}\n{SHEET}\n\
         @media (max-width:{}px){{.when,.says{{display:none}}}}\n\
         @media (max-width:{}px){{.bin{{display:flex}}}}\n\
         @media (min-width:{}px) and (max-width:{beside}px){{.when,.says{{display:none}}}}\n\
         @media (max-width:{}px){{.deleted .size{{display:none}}}}\n\
         @media (max-width:{}px){{.deleted .ago{{display:none}}}}",
        tokens::css(),
        tokens::NO_WHEN,
        look::NARROW,
        look::NARROW + 1,
        tokens::NO_SIZE,
        tokens::NO_DELETED,
    )
}

const SHEET: &str = "\
.bar{flex-shrink:0;box-sizing:border-box;min-height:var(--bar-height);padding-right:var(--pad);\
display:flex;flex-wrap:wrap;align-items:center;gap:0 var(--gap);\
border-bottom:var(--hair) solid var(--rule)}
.path{flex:1 1 var(--about-width);min-width:0;box-sizing:border-box;max-height:var(--path-max);overflow-y:auto;\
padding:var(--gap) var(--pad);display:flex;flex-wrap:wrap;align-items:center;\
gap:var(--gap-small)}
.step{display:flex;align-items:center;gap:var(--gap-small)}
.crumb{max-width:var(--crumb-max);padding:var(--gap-small) var(--gap);\
border-radius:var(--radius);color:var(--quiet);cursor:pointer;\
overflow:hidden;text-overflow:ellipsis;white-space:pre}
.crumb:hover{background:var(--hover)}
.here{color:var(--ink);font-weight:var(--weight-strong)}
.bin{display:none;padding:0 var(--gap)}
.choices .button{min-width:var(--choice-width)}
.choices .bin{min-width:0}
.choices{max-width:100%;flex-wrap:wrap;justify-content:flex-end}
.bar .choices{padding:var(--gap-small) 0}
.transfer .problem{white-space:pre-wrap;overflow-wrap:anywhere;max-height:var(--title-max);\
overflow-y:auto}
.arrow{flex-shrink:0;width:var(--arrow);height:var(--arrow)}
.list{flex:1;min-height:0;overflow-y:auto;box-sizing:border-box;padding:var(--gap)}
.size{width:var(--size-width)}
.when{width:var(--when-width)}
.outside{display:flex;align-items:center;gap:var(--gap-small)}
.note{flex:1 1 100%}
.ago,.left{width:var(--days-width)}
.place{flex:1;min-width:0;text-align:left;overflow:hidden;white-space:pre}
.deleted .name{flex-grow:2}
.more{justify-content:center;color:var(--accent);font-weight:var(--weight-strong)}
.cut{display:flex;align-items:center;justify-content:center;gap:var(--gap-wide);\
padding:var(--gap-wide);color:var(--quiet)}";
