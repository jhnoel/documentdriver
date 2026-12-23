use crate::*;
use gostd::fmt::q;
use gostd::strconv::{format_float, parse_uint};
use gostd::{Result, bail};
use vsdx_vsd::Category;

/// themeValFunc is the opening of a THEMEVAL formula.
pub(crate) const THEME_VAL_FUNC: &str = "THEMEVAL(";

/// themeVal is one parsed THEMEVAL formula, THEMEVAL(["name"][,default])
/// (the ShapeSheet reference, themeval-function.md): the theme property
/// it names ("" for none) and its default, the second argument as
/// stored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ThemeVal {
    pub(crate) name: String,
    pub(crate) def: String,
    pub(crate) has_default: bool,
}

/// parseThemeVal parses f as a whole THEMEVAL formula: THEMEVAL(),
/// THEMEVAL("name") or THEMEVAL(["name"],default), where the outer
/// parentheses enclose the rest of f. Anything else (THEMEVAL(3), a
/// THEMEVAL inside another expression) reports false.
pub(crate) fn parse_theme_val(f: &str) -> Option<ThemeVal> {
    let mut args = f.strip_prefix(THEME_VAL_FUNC)?.strip_suffix(')')?;
    if !balanced(args) {
        return None;
    }
    let mut tv = ThemeVal::default();
    if let Some(rest) = args.strip_prefix('"') {
        let (name, after) = rest.split_once('"').filter(|(name, _)| !name.is_empty())?;
        tv.name = name.to_string();
        args = after;
    }
    if args.is_empty() {
        return Some(tv);
    }
    tv.def = args
        .strip_prefix(',')
        .filter(|def| !def.is_empty())?
        .to_string();
    tv.has_default = true;
    Some(tv)
}

/// balanced reports whether the parentheses of s outside its quoted
/// strings close every one they open and never close more, so that s
/// is the argument list of one call.
pub(crate) fn balanced(s: &str) -> bool {
    let mut depth = 0i64;
    let mut quoted = false;
    for c in s.bytes() {
        match c {
            b'"' => quoted = !quoted,
            _ if quoted => {}
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0 && !quoted
}

impl Resolver {
    /// inheritedFormula returns the THEMEVAL formula s inherits for the cell
    /// at k from its master shape or style chain: the first sheet on the
    /// chain Cell follows, s's own left out, that stores the cell with a
    /// formula other than F="Inh". It reports false when that formula is
    /// not a whole THEMEVAL formula (parseThemeVal), when no sheet stores
    /// one or when a Del="1" blocks the chain.
    pub(crate) fn inherited_formula(
        &self,
        s: Option<&Shape>,
        k: &vsdx_sheet::Key,
    ) -> Option<ThemeVal> {
        s?;
        let master = self.master_shape(s);
        if let Some(sh) = master.as_ref().and_then(|m| m.own_sheet()) {
            if sh.deleted(k) {
                return None;
            }
            if let Some(c) = sh.cell(k).filter(|c| !c.inherited()) {
                return cell_theme_val(&c);
            }
        }
        let category = vsdx_vsd::style_category(&k.section, &k.cell);
        let id = style_start(s, master.as_deref(), category)?;
        let mut found = None;
        let mut visit = |sh: &std::rc::Rc<vsdx_sheet::Sheet>| {
            if sh.deleted(k) {
                return true;
            }
            if let Some(c) = sh.cell(k).filter(|c| !c.inherited()) {
                found = cell_theme_val(&c);
                return true;
            }
            false
        };
        if category == Category::PageCategory {
            for sub in STYLE_CATEGORIES {
                if self.style_walk(sub, id, &mut visit) {
                    break;
                }
            }
        } else {
            self.style_walk(category, id, &mut visit);
        }
        found
    }
}

/// cellThemeVal parses the formula of stored cell c as a THEMEVAL
/// formula; a cell with no formula reports false.
pub(crate) fn cell_theme_val(c: &vsdx_sheet::SheetCell) -> Option<ThemeVal> {
    if c.has_f { parse_theme_val(&c.f) } else { None }
}

impl Resolver {
    /// inheritedThemeVal evaluates THEMEVAL formula tv, inherited by s for
    /// the cell at k, in s's context: for a shape with No Theme (its
    /// ThemeIndex, ColorSchemeIndex or FontSchemeIndex 0) the default when
    /// tv has one (themeDefault); otherwise ThemeValue, when tv names no
    /// property or the cell's own (theme.PropOf), and fromTheme true. Any
    /// other property name is not derived.
    pub(crate) fn inherited_theme_val(
        &self,
        s: Option<&Shape>,
        k: &vsdx_sheet::Key,
        tv: &ThemeVal,
    ) -> Result<(String, bool)> {
        if self.no_theme(s)? && tv.has_default {
            let font =
                k.section == vsdx_vsd::SECTION_CHARACTER && k.cell == vsdx_vsd::CELL_CHAR_FONT;
            let v = if font {
                font_default(&tv.def)
            } else {
                theme_default(&tv.def)
            };
            return Ok((v?, false));
        }
        let Some(prop) = vsdx_theme::prop_of(&k.section, &k.cell) else {
            bail!("theme property of {} not derived", k.cell)
        };
        if !tv.name.is_empty() && tv.name != prop {
            bail!("THEMEVAL({}) in a {} cell not derived", q(&tv.name), k.cell);
        }
        Ok((self.theme_value(s, k)?, true))
    }

    /// noTheme reports whether s has No Theme: its effective ThemeIndex,
    /// ColorSchemeIndex or FontSchemeIndex is 0 (MS-VSDX 2.5.3.160). An
    /// index that cannot be derived is an error.
    pub(crate) fn no_theme(&self, s: Option<&Shape>) -> Result<bool> {
        for name in [
            vsdx_theme::CELL_THEME_INDEX,
            vsdx_theme::CELL_COLOR_SCHEME,
            vsdx_theme::CELL_FONT_SCHEME,
        ] {
            if self.theme_index(s, name)? == 0 {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// themeDefault returns the value of THEMEVAL default def as Visio
/// stores it: RGB(r,g,b) with integer components 0 to 255 as
/// "#RRGGBB", and a number with an optional sign and unit (0.24PT,
/// 0DT) in internal units (units.Split, units.Convert: inches for a
/// length). Anything else is not derived.
pub(crate) fn theme_default(def: &str) -> Result<String> {
    if let Some(c) = rgb_literal(def) {
        return Ok(c.hex());
    }
    let (num, neg) = match def.strip_prefix('-') {
        Some(rest) => (rest, true),
        None => (def.strip_prefix('+').unwrap_or(def), false),
    };
    match vsdx_units::split(num).and_then(|(v, unit)| vsdx_units::convert(v, &unit)) {
        Some(v) => Ok(format_float(if neg { -v } else { v }, 'g', -1, 64)),
        None => bail!("THEMEVAL default {} not derived", q(def)),
    }
}

/// fontDefault returns the face of THEMEVAL default def in a Character
/// Font cell, which stores a face name: a string literal "Name" with no
/// quote inside. A number is an index into the document's faces, which
/// a vsdx FaceName does not number (doc.Document.FaceNames): the
/// corpus's THEMEVAL("LatinFont",21) caches "Arial" as the second of
/// four faces, so it is not derived.
pub(crate) fn font_default(def: &str) -> Result<String> {
    match def
        .strip_prefix('"')
        .and_then(|d| d.strip_suffix('"'))
        .filter(|d| !d.contains('"'))
    {
        Some(face) => Ok(face.to_string()),
        None => bail!("THEMEVAL font default {} not derived", q(def)),
    }
}

/// rgbLiteral parses s as RGB(r,g,b) with three integer literals from 0
/// to 255.
pub(crate) fn rgb_literal(s: &str) -> Option<vsdx_theme::RGB> {
    let parts: Vec<&str> = s
        .strip_prefix("RGB(")?
        .strip_suffix(')')?
        .split(',')
        .collect();
    let [r, g, b] = parts[..] else { return None };
    let byte = |p| {
        parse_uint(gostd::strings::trim_space(p), 10, 8)
            .ok()
            .map(|n| n as u8)
    };
    Some(vsdx_theme::RGB([byte(r)?, byte(g)?, byte(b)?]))
}
