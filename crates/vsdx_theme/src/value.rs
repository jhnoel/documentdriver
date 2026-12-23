use crate::*;
use gostd::fmt::q;
use gostd::{bail, errorf};
use ooxml_tree::Node;
use vsdx_vsd::{NS_DRAWING_ML, NS_THEME};

/// The dynamic theme properties (vDynamicThemeString, MS-VSDX 2.5.9.12)
/// that Value evaluates. Every other property is not derived.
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
pub fn prop_of(section: &str, cell: &str) -> Option<&'static str> {
    match section {
        vsdx_vsd::SECTION_CHARACTER => match cell {
            vsdx_vsd::CELL_CHAR_COLOR => Some(TEXT_COLOR),
            vsdx_vsd::CELL_CHAR_FONT => Some(LATIN_FONT),
            _ => None,
        },
        "" => match cell {
            vsdx_vsd::CELL_FILL_FOREGND => Some(FILL_COLOR),
            vsdx_vsd::CELL_LINE_COLOR => Some(LINE_COLOR),
            vsdx_vsd::CELL_LINE_WEIGHT => Some(LINE_WEIGHT),
            vsdx_vsd::CELL_LINE_PATTERN => Some(LINE_PATTERN),
            vsdx_vsd::CELL_FILL_PATTERN => Some(FILL_PATTERN),
            _ => None,
        },
        _ => None,
    }
}

/// Context is what Value needs of the shape whose cell it evaluates.
pub struct Context<'a> {
    /// Index returns the effective value of a theme index or quick
    /// style cell of the shape (one of the Cell names above) as an
    /// integer, with 65534 already replaced by the page sheet's value
    /// and a cell no sheet stores as 0 (MS-VSDX 2.2.5.3.3.1); an error
    /// when it cannot be derived.
    pub index: &'a dyn Fn(&'static str) -> gostd::Result<i64>,
    /// Root returns the root style sheet's value of the host cell of
    /// p (MS-VSDX 2.2.5.2.4.1), for the No Theme column and a quick
    /// style matrix of 0; an error when it is not stored or not
    /// derived.
    pub root: &'a dyn Fn(&str) -> gostd::Result<String>,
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
pub fn value(t: Option<&Theme>, p: &str, c: &Context) -> gostd::Result<String> {
    let theme_ix = (c.index)(CELL_THEME_INDEX)?;
    let color_ix = (c.index)(CELL_COLOR_SCHEME)?;
    let font_ix = (c.index)(CELL_FONT_SCHEME)?;
    if theme_ix == 0 || color_ix == 0 || font_ix == 0 {
        return no_theme(p, c);
    }
    let Some(t) = t else {
        bail!("the document has no theme part")
    };
    t.check(COMP_THEME, theme_ix)?;
    let e = Eval { t, c };
    match p {
        FILL_COLOR | LINE_COLOR | TEXT_COLOR => {
            t.check(COMP_COLOR, color_ix)?;
            let col = e.colour(p)?;
            let bg = t
                .color(t.bkgnd, None)
                .map_err(|err| errorf!(wrap err; "background colour: {err}"))?;
            variation(p, col, bg, c)
        }
        LINE_WEIGHT | LINE_PATTERN => match e.line()? {
            None => root(p, c),
            Some(ln) if p == LINE_WEIGHT => line_weight(ln),
            Some(ln) => line_pattern(ln),
        },
        FILL_PATTERN => match e.fill()? {
            None => root(p, c),
            Some(f) => fill_pattern(f),
        },
        LATIN_FONT => {
            t.check(COMP_FONT, font_ix)?;
            if !t.has_faces {
                bail!("the theme part has no major and minor Latin face");
            }
            if t.major != t.minor {
                bail!(
                    "major face {} and minor face {} differ: which one applies is not derived",
                    q(&t.major),
                    q(&t.minor)
                );
            }
            Ok(t.major.clone())
        }
        _ => bail!("theme property {p} not derived"),
    }
}

/// root returns the root style sheet's value of p, for a quick style
/// matrix of 0 (MS-VSDX 2.4.4.272 and the other matrix cells).
pub(crate) fn root(p: &str, c: &Context) -> gostd::Result<String> {
    (c.root)(p).map_err(|err| errorf!(wrap err; "matrix 0: root style sheet: {err}"))
}

/// noTheme is Value for a shape whose ThemeIndex, ColorSchemeIndex or
/// FontSchemeIndex is 0: the "No Theme" column of vDynamicThemeString
/// (MS-VSDX 2.5.9.12), a literal colour (with QuickStyleVariation
/// applied against the No Theme background) or the root style sheet's
/// cell for the others.
pub(crate) fn no_theme(p: &str, c: &Context) -> gostd::Result<String> {
    let hex = match p {
        FILL_COLOR => NO_THEME_FILL,
        LINE_COLOR => NO_THEME_LINE,
        TEXT_COLOR => NO_THEME_TEXT,
        _ => {
            return (c.root)(p)
                .map_err(|err| errorf!(wrap err; "no theme: root style sheet: {err}"));
        }
    };
    let col = parse_hex(hex).unwrap_or_default();
    let bg = parse_hex(NO_THEME_BACKGROUND).unwrap_or_default();
    variation(p, col, bg, c)
}

/// variation applies QuickStyleVariation (MS-VSDX 2.4.4.278) to colour
/// col of p against background bg: with the property's bit set (0x2
/// text, 0x4 line, 0x8 fill) and a luminance difference under 16.66%,
/// white when the background's luminance is at most 72.92%; the other
/// branch (the colour of largest difference) is not derived. A value
/// above 15 is not derived.
pub(crate) fn variation(p: &str, col: RGB, bg: RGB, c: &Context) -> gostd::Result<String> {
    let v = (c.index)(CELL_QS_VARIATION)?;
    if v > 15 {
        bail!("{CELL_QS_VARIATION} {v} not derived");
    }
    let bit = match p {
        TEXT_COLOR => 2,
        LINE_COLOR => 4,
        FILL_COLOR => 8,
        _ => 0,
    };
    if v & bit == 0 {
        return Ok(col.hex());
    }
    if (col.lum() - bg.lum()).abs() >= CONTRAST_MIN {
        return Ok(col.hex());
    }
    if bg.lum() <= BACKGROUND_LIGHT_MAX {
        return Ok(RGB([255; 3]).hex());
    }
    bail!("{CELL_QS_VARIATION} contrast colour against a light background not derived")
}

/// eval evaluates one property of one shape against one theme.
pub(crate) struct Eval<'a> {
    pub(crate) t: &'a Theme,
    pub(crate) c: &'a Context<'a>,
}

impl<'a> Eval<'a> {
    /// connector reports whether the shape's fill, line and effect
    /// matrices refer to the connector scheme, by QuickStyleType (MS-VSDX
    /// 2.4.4.277): 0 by the shape's connector-ness, 1 and 2 never, 3
    /// always; other values are an error.
    pub(crate) fn connector(&self) -> gostd::Result<bool> {
        match (self.c.index)(CELL_QS_TYPE)? {
            0 => Ok(self.c.connector),
            1 | 2 => Ok(false),
            3 => Ok(true),
            qt => bail!("{CELL_QS_TYPE} {qt} not derived"),
        }
    }

    /// scheme returns the effect or connector scheme (conn) after checking
    /// its index cell against the theme part.
    pub(crate) fn scheme(&self, conn: bool) -> gostd::Result<&'a Scheme> {
        let (comp, cell, s) = if conn {
            (COMP_CONNECTOR, CELL_CONN_SCHEME, &self.t.connector)
        } else {
            (COMP_EFFECT, CELL_EFFECT_SCHEME, &self.t.effect)
        };
        let v = (self.c.index)(cell)?;
        self.t.check(comp, v)?;
        if !s.present {
            bail!("the theme part has no {comp} scheme");
        }
        Ok(s)
    }

    /// matrix returns the 1-based quick style slice of matrix cell name
    /// (MS-VSDX 2.4.4.27x): 1 to 6 as stored, 100 to 103 through the
    /// varStyle of VariationStyleIndex (pick chooses its index), and None
    /// for 0, the root style sheet.
    pub(crate) fn matrix(
        &self,
        name: &'static str,
        pick: fn(&VarStyle) -> Option<i64>,
    ) -> gostd::Result<Option<usize>> {
        let v = (self.c.index)(name)?;
        match v {
            0 => Ok(None),
            1..=6 => Ok(Some(v as usize)),
            100..=103 => {
                let vs = (self.c.index)(CELL_VAR_STYLE)?;
                let list = usize::try_from(vs)
                    .ok()
                    .and_then(|i| self.t.var_styles.get(i));
                let Some(style) = list.and_then(|l| l.get((v - 100) as usize)) else {
                    bail!("{name} {v}: variation style {vs} not in the theme part")
                };
                let Some(n) = pick(style) else {
                    bail!("{name} {v}: variation style index not stated")
                };
                if n < 1 {
                    // The indexes are 1-based positions in the style lists
                    // (theme slices 1 to 6); what 0 means is not stated.
                    bail!("{name} {v}: variation style index {n} not derived");
                }
                Ok(Some(n as usize))
            }
            _ => bail!("{name} {v} not derived"),
        }
    }

    /// slot returns the colour of quick style colour cell name (the
    /// QuickStyleFillColor table, MS-VSDX 2.4.4.271): 0 to 7 dk1, lt1,
    /// accent1 to accent6; 8 vt:bkgnd; 100 to 106 the variation colour
    /// scheme of VariationColorIndex (varColor1 for a monotone scheme,
    /// otherwise varColor1 to varColor7). Other values are not derived.
    pub(crate) fn slot(&self, name: &'static str) -> gostd::Result<RGB> {
        const SLOTS: [&str; 8] = [
            "dk1", "lt1", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
        ];
        let qs = (self.c.index)(name)?;
        let el = match qs {
            0..=7 => self.t.colors.get(SLOTS[qs as usize]).copied(),
            8 => self.t.bkgnd,
            100..=106 => {
                let vc = (self.c.index)(CELL_VAR_COLOR)?;
                let Some(v) = usize::try_from(vc)
                    .ok()
                    .and_then(|i| self.t.var_colors.get(i))
                else {
                    bail!("{name} {qs}: variation colour scheme {vc} not in the theme part")
                };
                v.colors[if v.monotone { 0 } else { (qs - 100) as usize }]
            }
            _ => bail!("{name} {qs} not derived"),
        };
        self.t
            .color(el, None)
            .map_err(|err| errorf!(wrap err; "{name} {qs}: {err}"))
    }

    /// withSlot evaluates colour element el with phClr the colour of quick
    /// style colour cell name; the slot is evaluated only when el uses it.
    pub(crate) fn with_slot(&self, el: Option<Node>, name: &'static str) -> gostd::Result<RGB> {
        if !uses_ph(el) {
            return self.t.color(el, None);
        }
        let ph = self.slot(name)?;
        self.t.color(el, Some(ph))
    }
}

/// usesPh reports whether colour element el is schemeClr phClr.
pub(crate) fn uses_ph(el: Option<Node>) -> bool {
    el.is_some_and(|el| el.local() == "schemeClr" && el.attr("val").is_some_and(|v| v == "phClr"))
}

impl Eval<'_> {
    /// colour evaluates FillColor, LineColor or TextColor before
    /// QuickStyleVariation.
    pub(crate) fn colour(&self, p: &str) -> gostd::Result<RGB> {
        match p {
            FILL_COLOR => {
                let Some(f) = self.fill()? else {
                    return self.root_colour(p);
                };
                if !f.is(NS_DRAWING_ML, "solidFill") {
                    bail!("fill style {} not derived", f.local());
                }
                return self.with_slot(f.first_element(), CELL_QS_FILL_COLOR);
            }
            LINE_COLOR => {
                let Some(ln) = self.line()? else {
                    return self.root_colour(p);
                };
                let Some(sf) = ln.child(NS_DRAWING_ML, "solidFill") else {
                    bail!("line style without solidFill not derived")
                };
                return self.with_slot(sf.first_element(), CELL_QS_LINE_COLOR);
            }
            _ => {}
        }
        let s = self.scheme(self.c.connector)?;
        let Some(m) = self.matrix(CELL_QS_FONT_MATRIX, |v| v.font)? else {
            return self.root_colour(p);
        };
        let Some(font) = s.fonts.get(m - 1) else {
            bail!("font style {m} not in the theme part")
        };
        let Some(cl) = font.child(NS_THEME, "color") else {
            bail!("font style {m} has no colour")
        };
        self.with_slot(cl.first_element(), CELL_QS_FONT_COLOR)
    }

    /// rootColour returns the root style sheet's colour of p, for a quick
    /// style matrix of 0.
    pub(crate) fn root_colour(&self, p: &str) -> gostd::Result<RGB> {
        let v = root(p, self.c)?;
        match parse_hex(&v) {
            Some(c) => Ok(c),
            None => bail!("matrix 0: root style sheet colour {} not derived", q(&v)),
        }
    }

    /// fill returns the fill style of the shape's QuickStyleFillMatrix in
    /// its scheme, or nil for matrix 0 (the root style sheet).
    pub(crate) fn fill(&self) -> gostd::Result<Option<Node>> {
        let s = self.scheme(self.connector()?)?;
        let Some(m) = self.matrix(CELL_QS_FILL_MATRIX, |v| v.fill)? else {
            return Ok(None);
        };
        match s.fills.get(m - 1) {
            Some(&f) => Ok(Some(f)),
            None => bail!("fill style {m} not in the theme part"),
        }
    }

    /// line returns the a:ln of the shape's QuickStyleLineMatrix in its
    /// scheme, or nil for matrix 0 (the root style sheet).
    pub(crate) fn line(&self) -> gostd::Result<Option<Node>> {
        let s = self.scheme(self.connector()?)?;
        let Some(m) = self.matrix(CELL_QS_LINE_MATRIX, |v| v.line)? else {
            return Ok(None);
        };
        match s.lines.get(m - 1) {
            Some(&ln) => Ok(Some(ln)),
            None => bail!("line style {m} not in the theme part"),
        }
    }
}

/// lineWeight returns the width of a:ln ln (EMU, ISO/IEC 29500-1
/// 20.1.2.2.24) in inches.
pub(crate) fn line_weight(ln: Node) -> gostd::Result<String> {
    match int_attr(ln, "w") {
        Some(w) => Ok(gostd::strconv::format_float(
            w as f64 / vsdx_vsd::EMU_PER_INCH as f64,
            'g',
            -1,
            64,
        )),
        None => bail!("line style has no width"),
    }
}

/// linePattern returns the Visio LinePattern of a:ln ln: 0 for
/// a:noFill, 1 for a:solidFill with no dash or a:prstDash solid (ISO/IEC
/// 29500-1 20.1.8.48); any other line is not derived.
pub(crate) fn line_pattern(ln: Node) -> gostd::Result<String> {
    if ln.child(NS_DRAWING_ML, "noFill").is_some() {
        return Ok("0".to_string());
    }
    if ln.child(NS_DRAWING_ML, "solidFill").is_none() {
        bail!("line style fill not derived");
    }
    if ln.child(NS_DRAWING_ML, "custDash").is_some() {
        bail!("custom dash not derived");
    }
    if let Some(d) = ln.child(NS_DRAWING_ML, "prstDash") {
        let v = d.attr("val").unwrap_or_default();
        if v != "solid" {
            bail!("dash {v} not derived");
        }
    }
    Ok("1".to_string())
}

/// fillPattern returns the Visio FillPattern of fill style f: 0 for
/// a:noFill, 1 for a:solidFill; any other fill (gradients, patterns,
/// pictures) is not derived.
pub(crate) fn fill_pattern(f: Node) -> gostd::Result<String> {
    if f.is(NS_DRAWING_ML, "noFill") {
        return Ok("0".to_string());
    }
    if f.is(NS_DRAWING_ML, "solidFill") {
        return Ok("1".to_string());
    }
    bail!("fill style {} not derived", f.local())
}

impl Theme {
    /// check reports whether index value v of component comp names the
    /// theme part's scheme: 65535 (a custom master scheme) and a value
    /// other than the part's schemeEnum are errors, as is a part that
    /// states no id for comp.
    pub(crate) fn check(&self, comp: &str, v: i64) -> gostd::Result<()> {
        if v == CUSTOM_SCHEME_INDEX {
            bail!("custom {comp} scheme ({v}) not derived");
        }
        match self.id(comp) {
            None => bail!("the theme part states no {comp} scheme id"),
            Some(id) if id != v => bail!("{comp} scheme {v} is not the theme part's ({id})"),
            Some(_) => Ok(()),
        }
    }
}
