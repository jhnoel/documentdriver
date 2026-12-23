use gostd::errors;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_vsd::{NS_DRAWING_ML, NS_THEME};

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
pub(crate) static COLOR_SLOTS: [&str; 12] = [
    "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
    "hlink", "folHlink",
];

/// Theme is one parsed theme part: the colour scheme with its vt:bkgnd
/// and variation colour lists, the effect and connector schemes' fill
/// and line lists and font styles, the variation style lists, the
/// major and minor Latin faces, and the scheme ids. It holds nodes of
/// the parsed part; it is read only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Theme {
    pub(crate) ids: BTreeMap<&'static str, i64>,
    /// slot name to its colour element
    pub(crate) colors: BTreeMap<&'static str, Node>,
    pub(crate) bkgnd: Option<Node>,
    pub(crate) var_colors: Vec<VarColors>,
    pub(crate) var_styles: Vec<Vec<VarStyle>>,
    pub(crate) effect: Scheme,
    pub(crate) connector: Scheme,
    pub(crate) major: String,
    pub(crate) minor: String,
    pub(crate) has_faces: bool,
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
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct VarColors {
    pub(crate) monotone: bool,
    pub(crate) colors: [Option<Node>; 7],
}

/// varStyle is one vt:varStyle: its fill, line and font indexes, each
/// absent when it did not parse.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct VarStyle {
    pub(crate) fill: Option<i64>,
    pub(crate) line: Option<i64>,
    pub(crate) font: Option<i64>,
}

gostd::sentinel! {
    /// ErrNotTheme is returned for a part whose root is not a:theme.
    pub fn err_not_theme = "not a DrawingML theme part"
}

/// Parse reads the theme part whose root element is root. A part whose
/// root is not a:theme, or that has no a:themeElements, is an error; a
/// component that is missing or malformed is left out, so evaluation
/// that needs it fails with its reason.
pub fn parse(root: impl Into<Option<Node>>) -> gostd::Result<Rc<Theme>> {
    let Some(root) = root.into().filter(|r| r.is(NS_DRAWING_ML, "theme")) else {
        return Err(err_not_theme());
    };
    let Some(te) = root.child(NS_DRAWING_ML, "themeElements") else {
        return Err(errors::new("theme part has no themeElements"));
    };
    let mut t = Theme::default();
    if let Some(cs) = te.child(NS_DRAWING_ML, "clrScheme") {
        t.read_colors(cs);
    }
    if let Some(fs) = te.child(NS_DRAWING_ML, "fontScheme") {
        t.read_fonts(fs);
    }
    if let Some(fm) = te.child(NS_DRAWING_ML, "fmtScheme") {
        t.effect.present = true;
        (t.effect.fills, t.effect.lines) = style_lists(fm);
    }
    for c in ext_children(te) {
        t.read_extension(c);
    }
    Ok(Rc::new(t))
}

impl Theme {
    /// readColors reads clrScheme cs: each slot's colour element, and its
    /// extensions (the scheme id, vt:bkgnd, vt:variationClrSchemeLst).
    pub(crate) fn read_colors(&mut self, cs: Node) {
        for name in COLOR_SLOTS {
            if let Some(c) = cs
                .child(NS_DRAWING_ML, name)
                .and_then(|slot| slot.first_element())
            {
                self.colors.insert(name, c);
            }
        }
        for c in ext_children(cs) {
            if c.is(NS_THEME, "schemeID") {
                self.set_id(COMP_COLOR, Some(c));
            } else if c.is(NS_THEME, "bkgnd") {
                self.bkgnd = c.first_element();
            } else if c.is(NS_THEME, "variationClrSchemeLst") {
                for v in c.elements_seq() {
                    if !v.is(NS_THEME, "variationClrScheme") {
                        continue;
                    }
                    let mut vc = VarColors {
                        monotone: v.attr("monotone").is_some_and(|m| m == "1" || m == "true"),
                        ..Default::default()
                    };
                    for (i, colour) in vc.colors.iter_mut().enumerate() {
                        *colour = v
                            .child(NS_THEME, &format!("varColor{}", i + 1))
                            .and_then(|el| el.first_element());
                    }
                    self.var_colors.push(vc);
                }
            }
        }
    }

    /// readFonts reads fontScheme fs: the major and minor Latin faces and
    /// the scheme id.
    pub(crate) fn read_fonts(&mut self, fs: Node) {
        let major = latin_face(fs.child(NS_DRAWING_ML, "majorFont"));
        let minor = latin_face(fs.child(NS_DRAWING_ML, "minorFont"));
        if let (Some(major), Some(minor)) = (major, minor) {
            (self.major, self.minor, self.has_faces) = (major, minor, true);
        }
        for c in ext_children(fs) {
            if c.is(NS_THEME, "schemeID") {
                self.set_id(COMP_FONT, Some(c));
            }
        }
    }
}

/// latinFace returns the typeface of font's a:latin child, or nil when
/// font or the child or the attribute is missing.
pub(crate) fn latin_face(font: Option<Node>) -> Option<String> {
    font?
        .child(NS_DRAWING_ML, "latin")?
        .attr("typeface")
        .map(|v| v.into_owned())
}

impl Theme {
    /// readExtension reads one child of a themeElements extension: the
    /// connector scheme, the scheme ids of the effect, connector and
    /// primary schemes, the font styles and the variation style lists.
    pub(crate) fn read_extension(&mut self, c: Node) {
        if c.is(NS_THEME, "fmtConnectorScheme") {
            self.connector.present = true;
            (self.connector.fills, self.connector.lines) = style_lists(c);
        } else if c.is(NS_THEME, "fmtSchemeEx") {
            self.set_id(COMP_EFFECT, c.child(NS_THEME, "schemeID"));
        } else if c.is(NS_THEME, "fmtConnectorSchemeEx") {
            self.set_id(COMP_CONNECTOR, c.child(NS_THEME, "schemeID"));
        } else if c.is(NS_THEME, "themeScheme") {
            self.set_id(COMP_THEME, c.child(NS_THEME, "schemeID"));
        } else if c.is(NS_THEME, "fontStylesGroup") {
            if let Some(g) = c.child(NS_THEME, "fontStyles") {
                self.effect.fonts = elements(g, NS_THEME, "fontProps");
            }
            if let Some(g) = c.child(NS_THEME, "connectorFontStyles") {
                self.connector.fonts = elements(g, NS_THEME, "fontProps");
            }
        } else if c.is(NS_THEME, "variationStyleSchemeLst") {
            for v in elements(c, NS_THEME, "variationStyleScheme") {
                let list = elements(v, NS_THEME, "varStyle")
                    .into_iter()
                    .map(|s| VarStyle {
                        fill: int_attr(s, "fillIdx"),
                        line: int_attr(s, "lineIdx"),
                        font: int_attr(s, "fontIdx"),
                    });
                self.var_styles.push(list.collect());
            }
        }
    }
}

/// styleLists returns the children of s's a:fillStyleLst and
/// a:lnStyleLst, in order.
pub(crate) fn style_lists(s: Node) -> (Vec<Node>, Vec<Node>) {
    let fills = s
        .child(NS_DRAWING_ML, "fillStyleLst")
        .map(|l| l.elements_seq().collect());
    let lines = s
        .child(NS_DRAWING_ML, "lnStyleLst")
        .map(|l| elements(l, NS_DRAWING_ML, "ln"));
    (fills.unwrap_or_default(), lines.unwrap_or_default())
}

/// elements returns the children of n that are elements uri:local, in
/// order.
pub(crate) fn elements(n: Node, uri: &str, local: &str) -> Vec<Node> {
    n.elements_seq().filter(|c| c.is(uri, local)).collect()
}

/// extChildren yields the children of every a:ext of n's a:extLst.
pub(crate) fn ext_children(n: Node) -> impl Iterator<Item = Node> {
    n.child(NS_DRAWING_ML, "extLst")
        .into_iter()
        .flat_map(|lst| lst.elements_seq())
        .filter(|ext| ext.is(NS_DRAWING_ML, "ext"))
        .flat_map(|ext| ext.elements_seq())
}

impl Theme {
    /// setID records the schemeEnum of vt:schemeID element id as the id of
    /// component comp; a missing element or an attribute that is not an
    /// integer records nothing.
    pub(crate) fn set_id(&mut self, comp: &'static str, id: Option<Node>) {
        if let Some(n) = id.and_then(|id| int_attr(id, "schemeEnum")) {
            self.ids.insert(comp, n);
        }
    }

    /// ID returns the scheme id of component comp (CompColor and the
    /// others), and false when the part does not state one.
    pub fn id(&self, comp: &str) -> Option<i64> {
        self.ids.get(comp).copied()
    }
}

/// intAttr returns attribute name of n as a non-negative integer of at
/// most 9 digits, and false when it is absent or not one.
pub(crate) fn int_attr(n: Node, name: &str) -> Option<i64> {
    let v = n.attr(name)?;
    if v.is_empty() || v.len() > 9 {
        return None;
    }
    gostd::strconv::atoi(&v).ok().filter(|&i| i >= 0)
}
