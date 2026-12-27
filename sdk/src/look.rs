// SPDX-License-Identifier: Apache-2.0
//! The look Kotton's own screens share: colours for a light and a dark window, spacing, text
//! sizes, and the styles of the few things those screens are made of.
//!
//! An app takes the whole of it with one call, before it first draws:
//!
//! ```rust,ignore
//! use kotton_sdk::{look, render::commit_css};
//!
//! commit_css(&*surface, &(look::css() + MY_OWN_RULES));
//! ```
//!
//! An app's own rules come after, and name the custom properties for every colour and length.
//! Nothing else in the kit uses this module, so an app that does not call it carries none of
//! it.
//!
//! | Class | What it dresses |
//! |---|---|
//! | `screen` | the whole window: a `sidebar`, if there is one, beside a `main` |
//! | `sidebar`, `side-row` | the places to go. `chosen` marks where the person is, and `last` is kept at the bottom |
//! | `row` | one thing in a list: an `icon`, a `name` that takes the room there is, and `cell`s. `chosen` is the selected one |
//! | `button` | a button, plain. `primary` is the one thing to press, and `destructive` is for what cannot be undone |
//! | `panel` | along the bottom: what is selected, or a question to confirm. An `about` holds a `title` with a `detail` or a `problem`, and `choices` holds the buttons |
//! | `empty` | what is said where a list would be |
//! | `on-light`, `on-dark` | a drawing for one theme only |
//!
//! The window is dark where its `prefers-color-scheme` is, and changes with it. A custom
//! property does not resolve inside an SVG, so an icon is drawn twice, in the colours of
//! [`LIGHT`] and of [`DARK`], and the sheet shows one. Put the words of a flex box in an
//! element of their own: loose ones keep the colour they were first drawn in.

/// One theme's colours, each also a custom property of the same name, as in `--accent-deep`.
pub struct Palette {
    /// Behind everything.
    pub ground: &'static str,
    /// Behind the sidebar.
    pub side: &'static str,
    /// The panel along the bottom.
    pub raised: &'static str,
    /// A line between two parts of the window, and a plain button's outline.
    pub rule: &'static str,
    /// Under the pointer.
    pub hover: &'static str,
    /// Names and sentences.
    pub ink: &'static str,
    /// What is said beside them.
    pub quiet: &'static str,
    /// The one thing to press, and a folder.
    pub accent: &'static str,
    /// The accent under the pointer.
    pub accent_deep: &'static str,
    /// A word on the accent.
    pub accent_ink: &'static str,
    /// Behind what is selected.
    pub chosen: &'static str,
    /// What cannot be undone, and why something could not be done.
    pub danger: &'static str,
    /// A word on it.
    pub danger_ink: &'static str,
}

pub const LIGHT: Palette = Palette {
    ground: "#F9F7F6",
    side: "#F3F0EE",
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
    side: "#0A1915",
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
    fn colours(&self) -> [(&'static str, &'static str); 13] {
        [
            ("ground", self.ground),
            ("side", self.side),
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

/// The width of a sidebar.
pub const SIDEBAR: u32 = 200;

/// The widest window that hides its sidebar, to give the room to `main`.
/// At this width and under, `.sidebar` is not shown and nothing stands in for it:
/// a screen gives another way to whatever its sidebar leads to.
pub const NARROW: u32 = 560;

/// The lengths, in logical pixels.
const LENGTHS: &[(&str, u32)] = &[
    ("hair", 1),
    ("gap-small", 4),
    ("gap", 8),
    ("gap-wide", 12),
    ("pad", 16),
    ("radius", 10),
    ("sidebar", SIDEBAR),
    ("side-row-height", 36),
    ("row-height", 44),
    ("panel-height", 64),
    // Below this the choices go under the words.
    ("about-width", 220),
    // Four lines and a half, so that a longer title is seen to go on.
    ("title-max", 98),
    ("button-height", 36),
    ("button-width", 88),
    ("icon", 20),
    ("text-small", 13),
    ("text", 15),
];

/// What is neither a colour nor a length. The face is the one Kotton carries, and what stands
/// in for a letter it lacks.
const TYPE: &[(&str, &str)] = &[
    ("face", "\"Geist\", system-ui, sans-serif"),
    ("weight", "400"),
    ("weight-strong", "600"),
    ("leading", "1.45"),
];

// A name is drawn with every space it has, since two can differ by one. A title shows the whole of
// it: it wraps, and past a height it scrolls, so that no name pushes a button away. `about` is a
// block because the renderer sizes a flex column by a child's height before its cap.
const SHEET: &str = "\
html,body{margin:0;width:100%;height:100%}
body{background:var(--ground);color:var(--ink);font-family:var(--face);\
font-size:var(--text);font-weight:var(--weight);line-height:var(--leading);cursor:default}
.screen{width:100%;height:100%;display:flex;overflow:hidden}
.main{flex:1;min-width:0;display:flex;flex-direction:column;overflow:hidden}
.sidebar{flex-shrink:0;box-sizing:border-box;width:var(--sidebar);padding:var(--gap);\
display:flex;flex-direction:column;gap:var(--gap-small);overflow:hidden;\
background:var(--side);border-right:var(--hair) solid var(--rule)}
.side-row{flex-shrink:0;box-sizing:border-box;height:var(--side-row-height);\
padding:0 var(--gap);display:flex;align-items:center;gap:var(--gap);\
border-radius:var(--radius);cursor:pointer}
.last{margin-top:auto}
.row{flex-shrink:0;box-sizing:border-box;height:var(--row-height);padding:0 var(--gap-wide);\
display:flex;align-items:center;gap:var(--gap-wide);border-radius:var(--radius);cursor:pointer}
.row:hover,.side-row:hover{background:var(--hover)}
.chosen,.chosen:hover{background:var(--chosen)}
.icon{flex-shrink:0;width:var(--icon);height:var(--icon)}
.on-dark{display:none}
.name{flex:1;min-width:0;max-height:calc(1em * var(--leading));\
overflow:hidden;text-overflow:ellipsis;white-space:pre}
.cell{flex-shrink:0;text-align:right;white-space:nowrap;\
font-size:var(--text-small);color:var(--quiet)}
.button{flex-shrink:0;box-sizing:border-box;height:var(--button-height);\
min-width:var(--button-width);padding:0 var(--pad);display:flex;align-items:center;\
justify-content:center;border-radius:var(--radius);border:var(--hair) solid var(--rule);\
font-weight:var(--weight-strong);white-space:nowrap;cursor:pointer}
.button:hover{background:var(--hover)}
.primary{background:var(--accent);border-color:var(--accent);color:var(--accent-ink)}
.primary:hover{background:var(--accent-deep)}
.destructive,.destructive:hover{background:var(--danger);border-color:var(--danger);\
color:var(--danger-ink)}
.panel{flex-shrink:0;box-sizing:border-box;min-height:var(--panel-height);\
padding:var(--gap-wide) var(--pad);display:flex;flex-wrap:wrap;align-items:center;\
gap:var(--gap-wide);background:var(--raised);border-top:var(--hair) solid var(--rule)}
.about{flex:1 1 var(--about-width);min-width:0}
.title{font-weight:var(--weight-strong);white-space:pre-wrap;overflow-wrap:anywhere;\
max-height:var(--title-max);overflow-y:auto}
.detail{font-size:var(--text-small);color:var(--quiet)}
.problem{font-size:var(--text-small);color:var(--danger)}
.choices{flex-shrink:0;margin-left:auto;display:flex;gap:var(--gap)}
.empty{flex:1;min-height:0;display:flex;flex-direction:column;align-items:center;\
justify-content:center;gap:var(--pad);padding:var(--pad);text-align:center;color:var(--quiet)}";

const DARK_SHEET: &str = ".on-light{display:none}.on-dark{display:block}";

/// The whole of it as one style sheet: the custom properties, then the rules.
pub fn css() -> String {
    let mut root = String::new();
    for (name, value) in LIGHT.colours().iter().chain(TYPE) {
        root.push_str(&format!("--{name}:{value};"));
    }
    for (name, px) in LENGTHS {
        root.push_str(&format!("--{name}:{px}px;"));
    }
    let mut dark = String::new();
    for (name, value) in DARK.colours() {
        dark.push_str(&format!("--{name}:{value};"));
    }
    format!(
        ":root{{{root}}}\n{SHEET}\n\
         @media (prefers-color-scheme:dark){{:root{{{dark}}}{DARK_SHEET}}}\n\
         @media (max-width:{NARROW}px){{.sidebar{{display:none}}}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of the custom properties `css` defines, and of those it uses.
    fn names(css: &str) -> (Vec<&str>, Vec<&str>) {
        let used = css.split("var(--").skip(1);
        let defined = css.split("--").skip(1).filter_map(|rest| {
            let (name, _) = rest.split_once([':', ')'])?;
            rest[name.len()..].starts_with(':').then_some(name)
        });
        (
            defined.collect(),
            used.map(|rest| rest.split(')').next().unwrap()).collect(),
        )
    }

    #[test]
    fn every_property_is_defined_and_used() {
        let css = css();
        let (defined, used) = names(&css);
        for name in &used {
            assert!(defined.contains(name), "{name} is not defined");
        }
        for name in &defined {
            assert!(used.contains(name), "{name} is not used");
        }
        assert!(!SHEET.contains('#'), "a colour outside the palettes");
        assert!(!SHEET.contains("px"), "a length outside the tokens");
    }

    #[test]
    fn a_dark_window_changes_every_colour() {
        let css = css();
        let (light, dark) = css
            .split_once("@media (prefers-color-scheme:dark){")
            .unwrap();
        for ((name, one), (_, other)) in LIGHT.colours().iter().zip(DARK.colours()) {
            assert_ne!(*one, other, "{name}");
            assert!(light.contains(&format!("--{name}:{one};")));
            assert!(dark.contains(&format!("--{name}:{other};")));
        }
        assert!(light.contains("\n.on-dark{display:none}"));
        assert!(dark.contains("}.on-light{display:none}.on-dark{display:block}}"));
    }

    #[test]
    fn words_are_readable_in_both_themes() {
        fn light_of(colour: &str) -> f64 {
            let part = |at: usize| {
                let c = f64::from(u8::from_str_radix(&colour[at..at + 2], 16).unwrap()) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
        }
        for (theme, p) in [("light", LIGHT), ("dark", DARK)] {
            for (word, behind) in [
                (p.ink, p.ground),
                (p.ink, p.side),
                (p.ink, p.raised),
                (p.ink, p.hover),
                (p.ink, p.chosen),
                (p.quiet, p.ground),
                (p.quiet, p.side),
                (p.quiet, p.raised),
                (p.quiet, p.hover),
                (p.quiet, p.chosen),
                (p.accent, p.ground),
                (p.accent, p.hover),
                (p.accent_ink, p.accent),
                (p.accent_ink, p.accent_deep),
                (p.danger, p.raised),
                (p.danger_ink, p.danger),
            ] {
                let (a, b) = (light_of(word), light_of(behind));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{theme}: {word} on {behind} is {ratio:.2}");
            }
        }
    }

    #[test]
    fn a_name_is_drawn_with_its_spaces_and_cannot_push_a_button_away() {
        let rule = |of: &str| {
            let at = SHEET.find(&format!("\n{of}{{")).unwrap();
            SHEET[at..].split('}').next().unwrap()
        };
        assert!(rule(".name").contains("white-space:pre"));
        assert!(rule(".title").contains("white-space:pre-wrap"));
        assert!(rule(".title").contains("max-height:"));
        assert!(rule(".title").contains("overflow-y:auto"));
        assert!(!rule(".about").contains("display:flex"), "see `SHEET`");
    }
}
