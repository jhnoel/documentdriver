use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// clrScheme's extension
pub const COMP_COLOR: &str = "color";

/// fontScheme's extension
pub const COMP_FONT: &str = "font";

/// vt:fmtSchemeEx
pub const COMP_EFFECT: &str = "effect";

/// vt:fmtConnectorSchemeEx
pub const COMP_CONNECTOR: &str = "connector";

/// vt:themeScheme (the primary scheme)
pub const COMP_THEME: &str = "theme";

/// colorSlots are the clrScheme children, by name (ISO/IEC 29500-1
/// 20.1.6.2).
pub(crate) static COLOR_SLOTS: [&'static str; 12] = [
    "dk1",
    "lt1",
    "dk2",
    "lt2",
    "accent1",
    "accent2",
    "accent3",
    "accent4",
    "accent5",
    "accent6",
    "hlink",
    "folHlink",
];

/// Theme is one parsed theme part: the colour scheme with its vt:bkgnd
/// and variation colour lists, the effect and connector schemes' fill
/// and line lists and font styles, the variation style lists, the
/// major and minor Latin faces, and the scheme ids. It holds nodes of
/// the parsed part; it is read only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Theme {
    pub(crate) ids: RefCell<std::collections::BTreeMap<String, i64>>,
    /// slot name to its colour element
    pub(crate) colors: RefCell<std::collections::BTreeMap<String, Node>>,
    pub(crate) bkgnd: Cell<Option<Node>>,
    pub(crate) var_colors: RefCell<Vec<VarColors>>,
    pub(crate) var_styles: RefCell<Vec<Vec<VarStyle>>>,
    pub(crate) effect: RefCell<Scheme>,
    pub(crate) connector: RefCell<Scheme>,
    pub(crate) major: RefCell<String>,
    pub(crate) minor: RefCell<String>,
    pub(crate) has_faces: Cell<bool>,
}

/// scheme is one effect or connector scheme: its fill and line style
/// lists (a:fillStyleLst, a:lnStyleLst children in order) and its font
/// styles (vt:fontProps in order).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Scheme {
    pub(crate) present: bool,
    pub(crate) fills: Vec<Node>,
    pub(crate) lines: Vec<Node>,
    pub(crate) fonts: Vec<Node>,
}

/// varColors is one vt:variationClrScheme: its monotone attribute and
/// its varColor1 to varColor7 colour elements (nil when absent).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct VarColors {
    pub(crate) monotone: bool,
    pub(crate) colors: [Node; 7],
}

/// varStyle is one vt:varStyle: its fill, line and font indexes, each
/// with whether it parsed.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct VarStyle {
    pub(crate) fill: i64,
    pub(crate) line: i64,
    pub(crate) font: i64,
    pub(crate) has_fill: bool,
    pub(crate) has_line: bool,
    pub(crate) has_f: bool,
}

gostd::sentinel! {
    /// ErrNotTheme is returned for a part whose root is not a:theme.
    pub fn err_not_theme = "not a DrawingML theme part"
}

/// Parse reads the theme part whose root element is root. A part whose
/// root is not a:theme, or that has no a:themeElements, is an error; a
/// component that is missing or malformed is left out, so evaluation
/// that needs it fails with its reason.
pub fn parse(root: impl Into<Option<Node>>) -> std::result::Result<Rc<Theme>, gostd::Error> {
    todo!()
}

impl Theme {
    /// readColors reads clrScheme cs: each slot's colour element, and its
    /// extensions (the scheme id, vt:bkgnd, vt:variationClrSchemeLst).
    pub(crate) fn read_colors(&self, cs: Node) {
        todo!()
    }

    /// readFonts reads fontScheme fs: the major and minor Latin faces and
    /// the scheme id.
    pub(crate) fn read_fonts(&self, fs: Node) {
        todo!()
    }
}

/// latinFace returns the typeface of font's a:latin child, or nil when
/// font or the child or the attribute is missing.
pub(crate) fn latin_face(font: impl Into<Option<Node>>) -> Option<String> {
    todo!()
}

impl Theme {
    /// readExtension reads one child of a themeElements extension: the
    /// connector scheme, the scheme ids of the effect, connector and
    /// primary schemes, the font styles and the variation style lists.
    pub(crate) fn read_extension(&self, c: Node) {
        todo!()
    }
}

/// styleLists returns the children of s's a:fillStyleLst and
/// a:lnStyleLst, in order.
pub(crate) fn style_lists(s: Node) -> (Vec<Node>, Vec<Node>) {
    todo!()
}

/// elements returns the children of n that are elements uri:local, in
/// order.
pub(crate) fn elements(n: Node, uri: &str, local: &str) -> Vec<Node> {
    todo!()
}

/// extChildren yields the children of every a:ext of n's a:extLst.
pub(crate) fn ext_children(n: Node) -> Rc<dyn Fn(&mut dyn FnMut(Node) -> bool)> {
    todo!()
}

impl Theme {
    /// setID records the schemeEnum of vt:schemeID element id as the id of
    /// component comp; a missing element or an attribute that is not an
    /// integer records nothing.
    pub(crate) fn set_id(&self, comp: &str, id: impl Into<Option<Node>>) {
        todo!()
    }

    /// ID returns the scheme id of component comp (CompColor and the
    /// others), and false when the part does not state one.
    pub fn id(&self, comp: &str) -> Option<i64> {
        todo!()
    }
}

/// intAttr returns attribute name of n as a non-negative integer of at
/// most 9 digits, and false when it is absent or not one.
pub(crate) fn int_attr(n: Node, name: &str) -> Option<i64> {
    todo!()
}
