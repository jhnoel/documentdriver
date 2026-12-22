use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// HighlightColor is the ECMA-376 ST_HighlightColor palette; HighlightNone
/// is an explicit off override.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HighlightColor(pub u8);

/// The highlight palette, in api.rs order.
pub const HIGHLIGHT_BLACK: HighlightColor = HighlightColor(0);

pub const HIGHLIGHT_BLUE: HighlightColor = HighlightColor(1);

pub const HIGHLIGHT_CYAN: HighlightColor = HighlightColor(2);

pub const HIGHLIGHT_GREEN: HighlightColor = HighlightColor(3);

pub const HIGHLIGHT_MAGENTA: HighlightColor = HighlightColor(4);

pub const HIGHLIGHT_RED: HighlightColor = HighlightColor(5);

pub const HIGHLIGHT_YELLOW: HighlightColor = HighlightColor(6);

pub const HIGHLIGHT_WHITE: HighlightColor = HighlightColor(7);

pub const HIGHLIGHT_DARK_BLUE: HighlightColor = HighlightColor(8);

pub const HIGHLIGHT_DARK_CYAN: HighlightColor = HighlightColor(9);

pub const HIGHLIGHT_DARK_GREEN: HighlightColor = HighlightColor(10);

pub const HIGHLIGHT_DARK_MAGENTA: HighlightColor = HighlightColor(11);

pub const HIGHLIGHT_DARK_RED: HighlightColor = HighlightColor(12);

pub const HIGHLIGHT_DARK_YELLOW: HighlightColor = HighlightColor(13);

pub const HIGHLIGHT_DARK_GRAY: HighlightColor = HighlightColor(14);

pub const HIGHLIGHT_LIGHT_GRAY: HighlightColor = HighlightColor(15);

pub const HIGHLIGHT_NONE: HighlightColor = HighlightColor(16);

pub(crate) static HIGHLIGHT_NAMES: [&'static str; 17] = [
    "black",
    "blue",
    "cyan",
    "green",
    "magenta",
    "red",
    "yellow",
    "white",
    "darkBlue",
    "darkCyan",
    "darkGreen",
    "darkMagenta",
    "darkRed",
    "darkYellow",
    "darkGray",
    "lightGray",
    "none",
];

pub(crate) static HIGHLIGHT_CSS: [&'static str; 17] = [
    "#000000",
    "#0000FF",
    "#00FFFF",
    "#00FF00",
    "#FF00FF",
    "#FF0000",
    "#FFFF00",
    "#FFFFFF",
    "#000080",
    "#008080",
    "#008000",
    "#800080",
    "#800000",
    "#808000",
    "#808080",
    "#C0C0C0",
    "transparent",
];

impl HighlightColor {
    /// String is the w:highlight value (api.rs as_str).
    pub fn string(self) -> String {
        todo!()
    }

    /// CSS is the CSS color reads write for the highlight.
    pub fn css(self) -> String {
        todo!()
    }
}

/// ParseHighlightColor parses a palette name such as "darkBlue".
pub fn parse_highlight_color(value: &str) -> std::result::Result<HighlightColor, gostd::Error> {
    todo!()
}

/// HighlightFromCSS returns the palette entry whose CSS color is value,
/// compared ASCII case-insensitively, as reads write it.
pub fn highlight_from_css(value: &str) -> std::result::Result<HighlightColor, gostd::Error> {
    todo!()
}
