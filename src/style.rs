// SPDX-License-Identifier: AGPL-3.0-or-later
//! How the window is laid out, beyond the look Kotton's screens share. Every colour and length
//! is a token's, the kit's or Files' own.

use kotton_sdk::look;

use crate::tokens;

/// Files' own rules, which follow the kit's.
pub fn css() -> String {
    // Beside the sidebar a list is narrower than its window by that much.
    let beside = tokens::SIDE + tokens::NO_WHEN;
    format!(
        "{}\n{SHEET}\n\
         @media (max-width:{}px){{.when,.outside .says{{display:none}}}}\n\
         @media (max-width:{}px){{{ON_TOP}}}\n\
         @media (min-width:{}px) and (max-width:{beside}px){{.when,.outside .says{{display:none}}}}\n\
         @media (max-width:{}px){{.deleted .size{{display:none}}}}\n\
         @media (max-width:{}px){{.deleted .ago,.deleted .from + .place{{display:none}}}}",
        tokens::css(),
        tokens::NO_WHEN,
        look::NARROW,
        look::NARROW + 1,
        tokens::NO_SIZE,
        tokens::NO_DELETED,
    )
}

/// A window with no room for a sidebar beside a folder has it along the top, in one line.
const ON_TOP: &str = "\
.screen{flex-direction:column}.main{min-height:0}\
.sidebar{display:flex;flex-direction:row;width:100%;border-right:none;\
border-bottom:var(--hair) solid var(--rule)}\
.drives{flex:1 1 0;min-width:0;flex-direction:row;overflow-x:auto;overflow-y:hidden}\
.drive{height:var(--side-row-height)}.under{display:none}.last{margin-top:0}";

const SHEET: &str = "\
.sidebar{width:var(--side-width)}
.drives{flex:0 1 auto;min-height:0;overflow-y:auto;display:flex;flex-direction:column;\
gap:var(--gap-small)}
.drive{height:var(--drive-height)}
.new{color:var(--accent);font-weight:var(--weight-strong);white-space:nowrap}
.stop{outline:var(--ring) solid var(--accent)}
.words{flex:1 1 auto;min-width:0}
.under{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:var(--text-small);\
color:var(--quiet)}
.bar{flex-shrink:0;box-sizing:border-box;min-height:var(--bar-height);padding-right:var(--pad);\
display:flex;flex-wrap:wrap;align-items:center;gap:0 var(--gap);\
border-bottom:var(--hair) solid var(--rule)}
.path{flex:1 1 var(--about-width);min-width:0;box-sizing:border-box;max-height:var(--path-max);overflow-y:auto;\
padding:var(--gap) var(--pad);display:flex;flex-wrap:wrap;align-items:center;\
gap:var(--gap-small)}
.step{display:flex;align-items:center;gap:var(--gap-small)}
.crumb{max-width:var(--crumb-max);box-sizing:border-box;padding:var(--gap-small) var(--gap);\
border-radius:var(--radius);color:var(--quiet);cursor:pointer}
.crumb:hover{background:var(--hover)}
.here{color:var(--ink);font-weight:var(--weight-strong)}
.choices .button{min-width:var(--choice-width)}
.choices{max-width:100%;flex-wrap:wrap;justify-content:flex-end}
.bar .choices{padding:var(--gap-small) 0}
.arrow{flex-shrink:0;width:var(--arrow);height:var(--arrow)}
.list{flex:1;min-height:0;overflow-y:auto;box-sizing:border-box;padding:var(--gap)}
.size{width:var(--size-width)}
.when{width:var(--when-width)}
.outside{display:flex;align-items:center;gap:var(--gap-small)}
.ago,.left{width:var(--days-width)}
.place,.from{flex:1;min-width:0;text-align:left;overflow:hidden;white-space:pre}
.row .name,.files .name,.words .name,.crumb .name{height:calc(1em * var(--leading));display:flex;flex-wrap:wrap;\
align-content:flex-start}
.whole{flex:9999 0 auto}
.cut-name{flex:1 1 0;min-width:0;overflow:hidden;display:flex}
.cut-name div{flex-shrink:0}
.cut-name .start{flex-shrink:1;min-width:0;height:calc(1em * var(--leading));overflow:hidden;\
white-space:pre-wrap;word-break:break-all}
.deleted .name{flex-grow:2}
.more{justify-content:center;color:var(--accent);font-weight:var(--weight-strong)}
.cut{display:flex;align-items:center;justify-content:center;gap:var(--gap-wide);\
padding:var(--gap-wide);color:var(--quiet)}
.row{position:relative}
.held,.held:hover{background:var(--hover)}
.renaming{height:auto;min-height:var(--row-height);flex-wrap:wrap;gap:0 var(--gap-wide);\
cursor:default}
.field{flex:1 1 0;min-width:0;height:var(--row-height);display:flex;align-items:center;\
margin-left:calc(0px - var(--field-out))}
.field input{flex:1;min-width:0;width:100%;box-sizing:border-box;height:var(--field-height);\
padding:0 var(--field-pad);border:var(--hair) solid var(--accent);\
border-radius:var(--radius-inner);background:var(--field);color:var(--field-ink);\
font-family:var(--face);font-size:var(--text);outline:none}
.refused{flex:0 0 100%;box-sizing:border-box;padding:0 0 var(--gap) calc(var(--icon) + var(--gap-wide));\
overflow-wrap:anywhere;white-space:pre-wrap}
.dots{flex-shrink:0;width:var(--dots);height:var(--dots);display:flex;align-items:center;\
justify-content:center;border-radius:var(--radius-inner);opacity:0}
.row:hover .dots,.chosen .dots,.held .dots,.dots:focus-visible{opacity:1}
.dots:hover,.held .open{background:var(--rule)}
.chosen .dots:hover,.chosen .open{background:var(--raised)}
.mark{flex-shrink:0;width:var(--mark);height:var(--mark)}
.behind{position:absolute;top:0;left:0;width:100%;height:100%;z-index:1;cursor:default}
.menu{position:absolute;z-index:2;right:var(--gap-wide);box-sizing:border-box;\
width:var(--menu-width);padding:var(--gap-small);background:var(--raised);\
border:var(--hair) solid var(--rule);border-radius:var(--radius);box-shadow:var(--lift);\
cursor:default}
.item{box-sizing:border-box;height:var(--item-height);padding:0 var(--gap-wide);display:flex;\
align-items:center;gap:var(--gap);border-radius:var(--radius-inner);white-space:nowrap}
.menu .item{cursor:pointer}
.menu .item:hover{background:var(--hover)}
.risk{color:var(--danger)}
.apart{height:var(--hair);margin:var(--gap-small) var(--gap);background:var(--rule)}
.strip{position:relative;flex-shrink:0;box-sizing:border-box;min-height:var(--strip-height);\
padding:var(--gap-small) var(--gap) var(--gap-small) var(--pad);display:flex;align-items:center;\
gap:var(--gap-small);background:var(--raised);border-top:var(--hair) solid var(--rule);\
font-size:var(--text-small);color:var(--quiet)}
.strip .file{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:pre;color:var(--ink)}
.strip .what{flex-shrink:0;white-space:nowrap}
.strip .long{min-width:0;max-height:var(--title-max);overflow-y:auto;white-space:pre-wrap;\
overflow-wrap:anywhere}
.strip .says{color:var(--ink)}
.in{flex-shrink:1;min-width:0;overflow:hidden;white-space:pre}
.act{flex-shrink:0;box-sizing:border-box;height:var(--dots);padding:0 var(--gap);display:flex;\
align-items:center;gap:var(--gap-small);border-radius:var(--radius-inner);color:var(--accent);\
font-weight:var(--weight-strong);font-size:var(--text-small);white-space:nowrap;cursor:pointer}
.act:hover,.count.open{background:var(--hover)}
.count{margin-left:calc(0px - var(--gap))}
.files{position:absolute;z-index:2;left:var(--gap);bottom:100%;box-sizing:border-box;\
min-width:var(--list-min);max-width:var(--list-max);padding:var(--gap-small);\
background:var(--raised);border:var(--hair) solid var(--rule);border-radius:var(--radius);\
box-shadow:var(--lift);color:var(--ink)}
.files .item{padding-right:var(--gap-small)}
.scrim{position:absolute;top:0;left:0;width:100%;height:100%;z-index:3;box-sizing:border-box;\
display:flex;align-items:center;justify-content:center;padding:var(--pad);background:var(--dim)}
.ask{box-sizing:border-box;width:var(--ask-width);max-width:100%;padding:var(--pad);\
background:var(--raised);border:var(--hair) solid var(--rule);border-radius:var(--radius);\
box-shadow:var(--lift)}
.ask .detail{margin-top:var(--gap-small)}
.ask .choices{margin-top:var(--pad)}
.pick{display:flex;flex-direction:column;max-height:100%}
.places{flex:0 1 var(--places-height);min-height:0;margin-top:var(--gap);display:flex;\
flex-direction:column}
.places .list{padding:var(--gap-small) 0}
.places .row{cursor:pointer;border-radius:var(--radius)}
.back{font-weight:var(--weight-strong)}";
