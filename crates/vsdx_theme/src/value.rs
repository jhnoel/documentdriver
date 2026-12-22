use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Prop is a dynamic theme property (vDynamicThemeString, MS-VSDX
/// 2.5.9.12) that Value evaluates.
pub type Prop = String;

/// The properties Value evaluates. Every other property is not derived.
pub const FILL_COLOR: &str = "FillColor";

pub const LINE_COLOR: &str = "LineColor";

pub const TEXT_COLOR: &str = "TextColor";

pub const LINE_WEIGHT: &str = "LineWeight";

pub const LINE_PATTERN: &str = "LinePattern";

pub const FILL_PATTERN: &str = "FillPattern";

pub const LATIN_FONT: &str = "LatinFont";

/// Theme index and quick style cell names (MS-VSDX 2.4.4).
pub const CELL_THEME_INDEX: &str = "ThemeIndex";

pub const CELL_COLOR_SCHEME: &str = "ColorSchemeIndex";

pub const CELL_EFFECT_SCHEME: &str = "EffectSchemeIndex";

pub const CELL_CONN_SCHEME: &str = "ConnectorSchemeIndex";

pub const CELL_FONT_SCHEME: &str = "FontSchemeIndex";

pub const CELL_VAR_COLOR: &str = "VariationColorIndex";

pub const CELL_VAR_STYLE: &str = "VariationStyleIndex";

pub const CELL_QS_LINE_COLOR: &str = "QuickStyleLineColor";

pub const CELL_QS_FILL_COLOR: &str = "QuickStyleFillColor";

pub const CELL_QS_FONT_COLOR: &str = "QuickStyleFontColor";

pub const CELL_QS_LINE_MATRIX: &str = "QuickStyleLineMatrix";

pub const CELL_QS_FILL_MATRIX: &str = "QuickStyleFillMatrix";

pub const CELL_QS_FONT_MATRIX: &str = "QuickStyleFontMatrix";

pub const CELL_QS_TYPE: &str = "QuickStyleType";

pub const CELL_QS_VARIATION: &str = "QuickStyleVariation";

/// the index cell's value is the page sheet's
pub const PAGE_INDEX: i64 = 65534;

/// a custom (master) colour scheme
pub const CUSTOM_SCHEME_INDEX: i64 = 65535;

pub(crate) const NO_THEME_FILL: &str = "#96AFCF";

pub(crate) const NO_THEME_LINE: &str = "#1F477D";

pub(crate) const NO_THEME_TEXT: &str = "#000000";

pub(crate) const NO_THEME_BACKGROUND: &str = "#FFFFFF";

pub(crate) const CONTRAST_MIN: f64 = 0.1666;

pub(crate) const BACKGROUND_LIGHT_MAX: f64 = 0.7292;

/// PropOf returns the property the bare THEMEVAL() of a cell evaluates
/// (MS-VSDX 2.5.3.160: "the dynamic theme property value of the
/// Cell_Type element that it resides in"): FillForegnd, LineColor,
/// LineWeight, LinePattern, FillPattern, and the Character section's
/// Color and Font, by the vDynamicThemeString table. Any other cell
/// reports false.
pub fn prop_of(section: &str, cell: &str) -> Option<Prop> {
    todo!()
}

/// Context is what Value needs of the shape whose cell it evaluates.
#[derive(Clone)]
pub struct Context {
    /// Index returns the effective value of a theme index or quick
    /// style cell of the shape (one of the Cell names above) as an
    /// integer, with 65534 already replaced by the page sheet's value
    /// and a cell no sheet stores as 0 (MS-VSDX 2.2.5.3.3.1); an error
    /// when it cannot be derived.
    pub index: Rc<dyn Fn(&str) -> std::result::Result<i64, gostd::Error>>,
    /// Root returns the root style sheet's value of the host cell of
    /// p (MS-VSDX 2.2.5.2.4.1), for the No Theme column and a quick
    /// style matrix of 0; an error when it is not stored or not
    /// derived.
    pub root: Rc<dyn Fn(&str) -> std::result::Result<String, gostd::Error>>,
    /// Connector reports whether the shape inherits from the style
    /// sheet named Connector (MS-VSDX 2.2.7.4.9).
    pub connector: bool,
}

/// Value evaluates the bare THEMEVAL() of the cell of property p for
/// the shape of c with theme t (nil when the document has no theme
/// part), as Visio stores the value: a colour "#RRGGBB", a weight in
/// inches, a pattern number, a face name. An error says why it is not
/// derived. The rules and their sources are in docs/vsdx-design.md
/// (Theme resolution).
pub fn value(t: Option<&Rc<Theme>>, p: &str, c: &Context) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// root returns the root style sheet's value of p, for a quick style
/// matrix of 0 (MS-VSDX 2.4.4.272 and the other matrix cells).
pub(crate) fn root(p: &str, c: &Context) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// noTheme is Value for a shape whose ThemeIndex, ColorSchemeIndex or
/// FontSchemeIndex is 0: the "No Theme" column of vDynamicThemeString
/// (MS-VSDX 2.5.9.12), a literal colour (with QuickStyleVariation
/// applied against the No Theme background) or the root style sheet's
/// cell for the others.
pub(crate) fn no_theme(p: &str, c: &Context) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// variation applies QuickStyleVariation (MS-VSDX 2.4.4.278) to colour
/// col of p against background bg: with the property's bit set (0x2
/// text, 0x4 line, 0x8 fill) and a luminance difference under 16.66%,
/// white when the background's luminance is at most 72.92%; the other
/// branch (the colour of largest difference) is not derived. A value
/// above 15 is not derived.
pub(crate) fn variation(p: &str, col: RGB, bg: RGB, c: &Context) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// eval evaluates one property of one shape against one theme.
#[derive(Clone)]
pub(crate) struct Eval {
    pub(crate) t: Rc<Theme>,
    pub(crate) c: Context,
}

impl Eval {
    /// connector reports whether the shape's fill, line and effect
    /// matrices refer to the connector scheme, by QuickStyleType (MS-VSDX
    /// 2.4.4.277): 0 by the shape's connector-ness, 1 and 2 never, 3
    /// always; other values are an error.
    pub(crate) fn connector(&self) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// scheme returns the effect or connector scheme (conn) after checking
    /// its index cell against the theme part.
    pub(crate) fn scheme(&self, conn: bool) -> std::result::Result<Scheme, gostd::Error> {
        todo!()
    }

    /// matrix returns the 1-based quick style slice of matrix cell name
    /// (MS-VSDX 2.4.4.27x): 1 to 6 as stored, 100 to 103 through the
    /// varStyle of VariationStyleIndex (pick chooses its index), and 0 for
    /// the root style sheet (reported by root true).
    pub(crate) fn matrix(&self, name: &str, pick: &mut dyn FnMut(VarStyle) -> Option<i64>) -> std::result::Result<(i64, bool), gostd::Error> {
        todo!()
    }

    /// slot returns the colour of quick style colour cell name (the
    /// QuickStyleFillColor table, MS-VSDX 2.4.4.271): 0 to 7 dk1, lt1,
    /// accent1 to accent6; 8 vt:bkgnd; 100 to 106 the variation colour
    /// scheme of VariationColorIndex (varColor1 for a monotone scheme,
    /// otherwise varColor1 to varColor7). Other values are not derived.
    pub(crate) fn slot(&self, name: &str) -> std::result::Result<RGB, gostd::Error> {
        todo!()
    }

    /// withSlot evaluates colour element el with phClr the colour of quick
    /// style colour cell name; the slot is evaluated only when el uses it.
    pub(crate) fn with_slot(&self, el: impl Into<Option<Node>>, name: &str) -> std::result::Result<RGB, gostd::Error> {
        todo!()
    }
}

/// usesPh reports whether colour element el is schemeClr phClr.
pub(crate) fn uses_ph(el: impl Into<Option<Node>>) -> bool {
    todo!()
}

impl Eval {
    /// colour evaluates FillColor, LineColor or TextColor before
    /// QuickStyleVariation.
    pub(crate) fn colour(&self, p: &str) -> std::result::Result<RGB, gostd::Error> {
        todo!()
    }

    /// rootColour returns the root style sheet's colour of p, for a quick
    /// style matrix of 0.
    pub(crate) fn root_colour(&self, p: &str) -> std::result::Result<RGB, gostd::Error> {
        todo!()
    }

    /// fill returns the fill style of the shape's QuickStyleFillMatrix in
    /// its scheme, or nil for matrix 0 (the root style sheet).
    pub(crate) fn fill(&self) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// line returns the a:ln of the shape's QuickStyleLineMatrix in its
    /// scheme, or nil for matrix 0 (the root style sheet).
    pub(crate) fn line(&self) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}

/// lineWeight returns the width of a:ln ln (EMU, ISO/IEC 29500-1
/// 20.1.2.2.24) in inches.
pub(crate) fn line_weight(ln: Node) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// linePattern returns the Visio LinePattern of a:ln ln: 0 for
/// a:noFill, 1 for a:solidFill with no dash or a:prstDash solid (ISO/IEC
/// 29500-1 20.1.8.48); any other line is not derived.
pub(crate) fn line_pattern(ln: Node) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// fillPattern returns the Visio FillPattern of fill style f: 0 for
/// a:noFill, 1 for a:solidFill; any other fill (gradients, patterns,
/// pictures) is not derived.
pub(crate) fn fill_pattern(f: Node) -> std::result::Result<String, gostd::Error> {
    todo!()
}

impl Theme {
    /// check reports whether index value v of component comp names the
    /// theme part's scheme: 65535 (a custom master scheme) and a value
    /// other than the part's schemeEnum are errors, as is a part that
    /// states no id for comp.
    pub(crate) fn check(&self, comp: &str, v: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
