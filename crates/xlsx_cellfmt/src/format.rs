use crate::*;
use std::borrow::Cow;

/// Format is a cell format in range.format's fields. A nil field is one
/// the format leaves at Excel's default (General, not bold, no fill, no
/// border, general and bottom alignment, no wrap) or one that cannot be
/// shown faithfully in these fields (Of says why); a set one is what
/// range.format would write to give a cell that format. Colours are
/// RRGGBB and enumerated values as OOXML spells them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Format {
    #[tag(json = "number_format,omitempty")]
    pub number_format: Option<String>,
    #[tag(json = "bold,omitempty")]
    pub bold: Option<bool>,
    #[tag(json = "italic,omitempty")]
    pub italic: Option<bool>,
    #[tag(json = "underline,omitempty")]
    pub underline: Option<bool>,
    #[tag(json = "color,omitempty")]
    pub color: Option<String>,
    #[tag(json = "fill,omitempty")]
    pub fill: Option<String>,
    #[tag(json = "align,omitempty")]
    pub align: Option<String>,
    #[tag(json = "valign,omitempty")]
    pub valign: Option<String>,
    #[tag(json = "wrap,omitempty")]
    pub wrap: Option<bool>,
    #[tag(json = "border,omitempty")]
    pub border: Option<String>,
    #[tag(json = "border_color,omitempty")]
    pub border_color: Option<String>,
}

/// Lists are the styles part's lists as stored: custom number formats by
/// id, and the bytes of each font, fill, border and cellXfs xf element
/// in order (an element's index is its id).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    pub num_fmts: std::collections::BTreeMap<i64, String>,
    pub fonts: Vec<String>,
    pub fills: Vec<String>,
    pub borders: Vec<String>,
    pub xfs: Vec<String>,
    /// Dxfs are the bytes of each dxfs entry (the differential formats
    /// conditional formats name by dxfId), in index order: sml.Entries,
    /// as for the other lists, so an mc:AlternateContent is its
    /// Fallback's dxf (Hancell wraps entries so, apache-poi
    /// style-alternate-content.xlsx).
    pub dxfs: Vec<String>,
    /// DxfsAmbiguous is a dxfs list holding an mc:AlternateContent whose
    /// branches differ in entries (sml.Entries): Dxfs holds the entries
    /// before it, and which entry a dxfId at or past len(Dxfs) names is
    /// not derived, so none is shown there and none is appended. It
    /// blocks no other style, unlike Ambiguous.
    pub dxfs_ambiguous: bool,
    /// Ambiguous names the first of fonts, fills, borders and cellXfs
    /// whose entries cannot be indexed ("" when all can): it holds an
    /// mc:AlternateContent whose branches differ in entries
    /// (sml.Entries). Its list holds the entries before it only.
    pub ambiguous: String,
    /// Strict is a styles part in the Strict namespace.
    pub strict: bool,
}

/// The reasons Of gives for a field it leaves out (a note's reason: no
/// document text but a style id).
pub const REASON_THEME_COLOR: &str = "a font, fill or border colour from the theme or the indexed palette is not shown (range.format writes #RRGGBB)";

pub const REASON_UNDERLINE: &str = "an underline other than single is not shown";

pub const REASON_PATTERN: &str = "a fill other than a solid colour is not shown";

pub const REASON_BORDER_EDGES: &str =
    "a border whose four edges differ is not shown (range.format sets all four)";

pub const REASON_UNREADABLE: &str = "a style that does not parse or names a font, fill or border the styles part does not have is not shown";

pub const REASON_NO_FORMAT_CODE: &str = "a number format id with no code is not shown";

pub const REASON_OUT_OF_CELL_XFS: &str = "a cell whose style index is not in cellXfs is not shown";

pub const REASON_BAD_VALUE: &str =
    "an alignment or border style the schema does not allow is not shown";

pub const REASON_FONT_FACE: &str =
    "a font name or size other than the workbook's default font is not shown";

/// Of returns cellXfs entry xf's format and the reasons for each field it
/// leaves out, in a fixed order without repeats. Rules, each the inverse
/// of what range.format writes:
///   - number_format: the xf's numFmtId as a code (a custom numFmt, else
///     the built-in one); General is the default and is not shown.
///   - bold, italic, underline: the font's <b>, <i>, <u> (val absent,
///     "1" or "true"; underline "single"); false is not shown.
///   - color, fill, border_color: an rgb="FFRRGGBB" colour as RRGGBB,
///     upper case; fill only for patternType="solid" (its fgColor).
///   - border: the style of all four edges (left or start, right or end,
///     top, bottom) when they are the same and not none.
///   - align, valign, wrap: the xf's <alignment> horizontal (not
///     general), vertical (not bottom) and wrapText.
pub fn of(l: &Lists, xf: i64) -> (Format, Vec<String>) {
    let mut f = Format::default();
    let mut why = Reasons::default();
    let Some(src) = usize::try_from(xf).ok().and_then(|i| l.xfs.get(i)) else {
        why.add(REASON_OUT_OF_CELL_XFS);
        return (f, why.list);
    };
    let Ok(e) = parse(src) else {
        why.add(REASON_UNREADABLE);
        return (f, why.list);
    };
    number_format(l, &e, &mut f, &mut why);
    if let Some(font) = listed(&l.fonts, &e, "fontId", &mut why) {
        // a default font that does not parse is no font
        let base = l
            .fonts
            .first()
            .and_then(|s| parse(s).ok())
            .unwrap_or_default();
        font_fields(&font, &base, &mut f, &mut why);
    }
    if let Some(fill) = listed(&l.fills, &e, "fillId", &mut why) {
        fill_field(&fill, &mut f, &mut why);
    }
    if let Some(border) = listed(&l.borders, &e, "borderId", &mut why) {
        border_fields(&border, &mut f, &mut why);
    }
    alignment(&e, &mut f, &mut why);
    (f, why.list)
}

/// reasons collects distinct reasons in the order first given.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Reasons {
    pub(crate) list: Vec<String>,
}

impl Reasons {
    /// add records reason once.
    pub(crate) fn add(&mut self, reason: &str) {
        if !self.list.iter().any(|s| s == reason) {
            self.list.push(reason.to_string());
        }
    }
}

/// listed returns the element of list that xf's attribute attr names (0
/// when absent); false, with a reason, when it is out of range or does
/// not parse.
pub(crate) fn listed<'a>(
    list: &'a [String],
    xf: &Element,
    attr: &str,
    why: &mut Reasons,
) -> Option<Element<'a>> {
    let id = match xf.attr(attr).map(|v| gostd::strconv::atoi(&v)) {
        None => 0,
        Some(Ok(n)) => n,
        Some(Err(_)) => {
            why.add(REASON_UNREADABLE);
            return None;
        }
    };
    if list.is_empty() && id == 0 {
        return None; // no list at all: nothing set
    }
    let e = usize::try_from(id)
        .ok()
        .and_then(|i| list.get(i))
        .and_then(|s| parse(s).ok());
    if e.is_none() {
        why.add(REASON_UNREADABLE);
    }
    e
}

/// numberFormat sets f's number format from xf's numFmtId.
pub(crate) fn number_format(l: &Lists, xf: &Element, f: &mut Format, why: &mut Reasons) {
    let Some(v) = xf.attr("numFmtId") else { return };
    let id = match gostd::strconv::atoi(&v) {
        Ok(id) if id >= 0 => id,
        _ => {
            why.add(REASON_NO_FORMAT_CODE);
            return;
        }
    };
    match l
        .num_fmts
        .get(&id)
        .cloned()
        .or_else(|| xlsx_numfmt::built_in(id))
    {
        Some(code) if !code.is_empty() => {
            if code != "General" {
                f.number_format = Some(code);
            }
        }
        _ => {
            if id != 0 {
                why.add(REASON_NO_FORMAT_CODE);
            }
        }
    }
}

/// fontFields sets bold, italic, underline and color from a <font>; a
/// colour, name or size the same as the workbook's default font (base,
/// font 0) is the default.
pub(crate) fn font_fields(font: &Element, base: &Element, f: &mut Format, why: &mut Reasons) {
    let Ok(kids) = font.children() else {
        why.add(REASON_UNREADABLE);
        return;
    };
    let base_kids = base.children().unwrap_or_default(); // an unreadable default font has no children to match
    let same = |c: &Element| {
        base_kids
            .iter()
            .find(|b| b.local == c.local)
            .is_some_and(|b| same_attrs(b, c))
    };
    let (mut name, mut size) = (false, false);
    for c in &kids {
        match c.local {
            "name" => name = true,
            "sz" => size = true,
            _ => continue,
        }
        if !same(c) {
            why.add(REASON_FONT_FACE);
        }
    }
    for b in &base_kids {
        if b.local == "name" && !name || b.local == "sz" && !size {
            why.add(REASON_FONT_FACE);
        }
    }
    for c in &kids {
        match c.local {
            "b" => {
                if on(c) {
                    f.bold = Some(true);
                }
            }
            "i" => {
                if on(c) {
                    f.italic = Some(true);
                }
            }
            "u" => match c.attr("val").as_deref() {
                None | Some("" | "single") => f.underline = Some(true),
                Some("none") => {}
                _ => why.add(REASON_UNDERLINE),
            },
            "color" => {
                if same(c) {
                    continue;
                }
                if let Some(rgb) = opaque_rgb(c, Some(why)) {
                    f.color = Some(rgb);
                }
            }
            _ => {}
        }
    }
}

/// fillField sets fill from a <fill> whose patternFill is solid.
pub(crate) fn fill_field(fill: &Element, f: &mut Format, why: &mut Reasons) {
    let Ok(kids) = fill.children() else {
        why.add(REASON_UNREADABLE);
        return;
    };
    for c in &kids {
        match c.local {
            "patternFill" => match c.attr("patternType").as_deref() {
                // No fill: "" and none are empty, gray125 is the
                // reserved second entry Excel writes.
                None | Some("" | "none" | "gray125") => {}
                Some("solid") => {
                    let Ok(fg) = c.children() else {
                        why.add(REASON_UNREADABLE);
                        return;
                    };
                    for g in &fg {
                        if g.local == "fgColor"
                            && let Some(rgb) = opaque_rgb(g, Some(why))
                        {
                            f.fill = Some(rgb);
                        }
                    }
                }
                _ => why.add(REASON_PATTERN),
            },
            "gradientFill" => why.add(REASON_PATTERN),
            _ => {}
        }
    }
}

/// borderFields sets border and border_color from a <border> whose four
/// edges share a style.
pub(crate) fn border_fields(border: &Element, f: &mut Format, why: &mut Reasons) {
    let Ok(kids) = border.children() else {
        why.add(REASON_UNREADABLE);
        return;
    };
    let mut edges: [Edge; 4] = Default::default(); // left, right, top, bottom
    for c in &kids {
        let side = match c.local {
            "left" | "start" => 0,
            "right" | "end" => 1,
            "top" => 2,
            "bottom" => 3,
            _ => continue,
        };
        let mut e = Edge {
            style: c.attr("style").unwrap_or_default(),
            auto: true,
            color: None,
        };
        let Ok(cs) = c.children() else {
            why.add(REASON_UNREADABLE);
            return;
        };
        for col in &cs {
            if col.local != "color" || is_automatic(col) {
                continue; // indexed 64 is the automatic colour, as range.format writes it
            }
            e.auto = false;
            if let Some(rgb) = opaque_rgb(col, None) {
                e.color = Some(rgb);
            }
        }
        edges[side] = e;
    }
    let [first, rest @ ..] = edges;
    for e in &rest {
        if e.style != first.style {
            if style_of(e) != "none" || style_of(&first) != "none" {
                why.add(REASON_BORDER_EDGES);
            }
            return;
        }
    }
    if style_of(&first) == "none" {
        return;
    }
    if rest
        .iter()
        .any(|e| e.auto != first.auto || e.color != first.color)
    {
        why.add(REASON_BORDER_EDGES);
        return;
    }
    if !first.auto && first.color.is_none() {
        // range.format's border without border_color writes the
        // automatic colour, so the style alone would not read back.
        why.add(REASON_THEME_COLOR);
        return;
    }
    if ooxml_schema::check_attr("x:CT_BorderPr", "style", &first.style).is_err() {
        why.add(REASON_BAD_VALUE);
        return;
    }
    f.border = Some(first.style.into_owned());
    if !first.auto {
        f.border_color = first.color;
    }
}

/// edge is one border edge: its style, and its colour (auto: the
/// automatic colour; color: an opaque RRGGBB, when known).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Edge<'a> {
    pub(crate) style: Cow<'a, str>,
    pub(crate) auto: bool,
    pub(crate) color: Option<String>,
}

/// styleOf returns an edge's style, "none" when it has none.
pub(crate) fn style_of<'a>(e: &'a Edge) -> &'a str {
    if e.style.is_empty() { "none" } else { &e.style }
}

/// alignment sets align, valign and wrap from xf's <alignment>.
pub(crate) fn alignment(xf: &Element, f: &mut Format, why: &mut Reasons) {
    let Ok(kids) = xf.children() else {
        why.add(REASON_UNREADABLE);
        return;
    };
    for c in &kids {
        if c.local != "alignment" {
            continue;
        }
        if let Some(v) = c.attr("horizontal").filter(|v| v != "general") {
            if ooxml_schema::check_attr("x:CT_CellAlignment", "horizontal", &v).is_err() {
                why.add(REASON_BAD_VALUE);
            } else {
                f.align = Some(v.into_owned());
            }
        }
        if let Some(v) = c.attr("vertical").filter(|v| v != "bottom") {
            if ooxml_schema::check_attr("x:CT_CellAlignment", "vertical", &v).is_err() {
                why.add(REASON_BAD_VALUE);
            } else {
                f.valign = Some(v.into_owned());
            }
        }
        if c.attr("wrapText").is_some_and(|v| is_one(&v)) {
            f.wrap = Some(true);
        }
    }
}

/// sameAttrs reports whether a and b have the same attributes with the
/// same decoded values, in any order.
pub(crate) fn same_attrs(a: &Element, b: &Element) -> bool {
    let mut n = 0;
    for at in ooxml_xmlscan::attrs(a.src, a.tok) {
        n += 1;
        if b.attr(at.name(a.src)) != Some(at.value(a.src)) {
            return false;
        }
    }
    n == ooxml_xmlscan::attrs(b.src, b.tok).count()
}

/// on reports whether a boolean font property (<b>, <i>) is on: val
/// absent, "1" or "true".
pub(crate) fn on(e: &Element) -> bool {
    e.attr("val").is_none_or(|v| is_one(&v))
}

/// opaqueRGB returns a colour element's rgb as RRGGBB, upper case, when
/// it is rgb="FFRRGGBB"; otherwise false, and when why is set a reason
/// (a theme, indexed or translucent colour). An auto colour is false
/// without a reason.
pub(crate) fn opaque_rgb(c: &Element, why: Option<&mut Reasons>) -> Option<String> {
    if let Some(v) = c.attr("rgb") {
        let b = v.as_bytes();
        if b.len() == 8 && b[..2].eq_ignore_ascii_case(b"FF") && is_hex(&b[2..]) {
            return Some(v[2..].to_ascii_uppercase());
        }
    }
    if c.attr("auto").is_some_and(|v| is_one(&v)) {
        return None;
    }
    if let Some(why) = why {
        why.add(REASON_THEME_COLOR);
    }
    None
}

/// is_automatic reports whether a colour element is the automatic colour:
/// indexed 64, or auto.
pub(crate) fn is_automatic(c: &Element) -> bool {
    c.attr("indexed").is_some_and(|v| v == "64") || c.attr("auto").is_some_and(|v| is_one(&v))
}

/// is_one reports whether a boolean attribute's value is "1" or "true".
fn is_one(v: &str) -> bool {
    v == "1" || v == "true"
}

/// isHex reports whether s is all hexadecimal digits.
pub(crate) fn is_hex(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(u8::is_ascii_hexdigit)
}

impl Format {
    /// Key is a text equal for two Formats exactly when every field is: the
    /// grouping key of read's style regions.
    pub fn key(&self) -> String {
        let mut b = String::new();
        for s in [
            &self.number_format,
            &self.color,
            &self.fill,
            &self.align,
            &self.valign,
            &self.border,
            &self.border_color,
        ] {
            match s {
                None => b.push_str("\0-"),
                Some(s) => {
                    b.push_str("\0=");
                    b.push_str(s);
                }
            }
        }
        for v in [self.bold, self.italic, self.underline, self.wrap] {
            b.push_str(match v {
                None => "\0-",
                Some(true) => "\0t",
                Some(false) => "\0f",
            });
        }
        b
    }

    /// Empty reports whether f sets no field.
    pub fn empty(&self) -> bool {
        *self == Format::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// sp is a set text field.
    fn sp(s: &str) -> Option<String> {
        Some(s.to_string())
    }

    /// base is a new Excel workbook's lists; each case appends its own font,
    /// fill, border and xf and reads that xf.
    fn base() -> Lists {
        Lists {
            num_fmts: [(164, "0.0%".to_string())].into(),
            fonts: vec![r#"<font><sz val="11"/><color theme="1"/><name val="Calibri"/><family val="2"/><scheme val="minor"/></font>"#.to_string()],
            fills: vec![r#"<fill><patternFill patternType="none"/></fill>"#.to_string(), r#"<fill><patternFill patternType="gray125"/></fill>"#.to_string()],
            borders: vec!["<border><left/><right/><top/><bottom/><diagonal/></border>".to_string()],
            xfs: vec![r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#.to_string()],
            ..Default::default()
        }
    }

    /// What other writers store that range.format does not write: theme and
    /// indexed colours, patterns, unequal or Strict edges, underline kinds,
    /// font faces, val forms and broken references.
    #[test]
    fn of_xf() {
        // name, the element of its own, xf, format, reasons
        let cases: &[(&str, &str, &str, Format, &[&str])] = &[
            (
                "default",
                "",
                r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0"/>"#,
                Format::default(),
                &[],
            ),
            (
                "default font colour is no colour",
                r#"<font><b/><sz val="11"/><color theme="1"/><name val="Calibri"/></font>"#,
                r#"<xf fontId="1"/>"#,
                Format {
                    bold: Some(true),
                    ..Default::default()
                },
                &[],
            ),
            (
                "lower-case rgb",
                r#"<font><sz val="11"/><color rgb="ff1f4e79"/><name val="Calibri"/></font>"#,
                r#"<xf fontId="1"/>"#,
                Format {
                    color: sp("1F4E79"),
                    ..Default::default()
                },
                &[],
            ),
            (
                "translucent rgb",
                r#"<font><sz val="11"/><color rgb="801F4E79"/><name val="Calibri"/></font>"#,
                r#"<xf fontId="1"/>"#,
                Format::default(),
                &[REASON_THEME_COLOR],
            ),
            (
                "theme font colour",
                r#"<font><sz val="11"/><color theme="4" tint="0.4"/><name val="Calibri"/></font>"#,
                r#"<xf fontId="1"/>"#,
                Format::default(),
                &[REASON_THEME_COLOR],
            ),
            (
                "b val 0 and i true",
                r#"<font><b val="0"/><i val="true"/><sz val="11"/><color theme="1"/><name val="Calibri"/></font>"#,
                r#"<xf fontId="1"/>"#,
                Format {
                    italic: Some(true),
                    ..Default::default()
                },
                &[],
            ),
            (
                "double underline",
                r#"<font><u val="double"/><sz val="11"/><color theme="1"/><name val="Calibri"/></font>"#,
                r#"<xf fontId="1"/>"#,
                Format::default(),
                &[REASON_UNDERLINE],
            ),
            (
                "other face",
                r#"<font><sz val="14"/><color theme="1"/><name val="Arial"/></font>"#,
                r#"<xf fontId="1"/>"#,
                Format::default(),
                &[REASON_FONT_FACE],
            ),
            (
                "solid theme fill",
                r#"<fill><patternFill patternType="solid"><fgColor theme="4"/><bgColor indexed="64"/></patternFill></fill>"#,
                r#"<xf fillId="2"/>"#,
                Format::default(),
                &[REASON_THEME_COLOR],
            ),
            (
                "solid rgb fill",
                r#"<fill><patternFill patternType="solid"><fgColor rgb="FFFFFF00"/></patternFill></fill>"#,
                r#"<xf fillId="2"/>"#,
                Format {
                    fill: sp("FFFF00"),
                    ..Default::default()
                },
                &[],
            ),
            (
                "pattern fill",
                r#"<fill><patternFill patternType="darkGrid"><fgColor rgb="FFFFFF00"/></patternFill></fill>"#,
                r#"<xf fillId="2"/>"#,
                Format::default(),
                &[REASON_PATTERN],
            ),
            (
                "gradient fill",
                r#"<fill><gradientFill degree="90"><stop position="0"><color theme="0"/></stop></gradientFill></fill>"#,
                r#"<xf fillId="2"/>"#,
                Format::default(),
                &[REASON_PATTERN],
            ),
            (
                "box border",
                r#"<border><left style="thin"><color indexed="64"/></left><right style="thin"><color indexed="64"/></right><top style="thin"><color indexed="64"/></top><bottom style="thin"><color indexed="64"/></bottom><diagonal/></border>"#,
                r#"<xf borderId="1"/>"#,
                Format {
                    border: sp("thin"),
                    ..Default::default()
                },
                &[],
            ),
            (
                "Strict edges",
                r#"<border><start style="medium"><color rgb="FFFF0000"/></start><end style="medium"><color rgb="FFFF0000"/></end><top style="medium"><color rgb="FFFF0000"/></top><bottom style="medium"><color rgb="FFFF0000"/></bottom></border>"#,
                r#"<xf borderId="1"/>"#,
                Format {
                    border: sp("medium"),
                    border_color: sp("FF0000"),
                    ..Default::default()
                },
                &[],
            ),
            (
                "bottom only",
                r#"<border><left/><right/><top/><bottom style="thin"/><diagonal/></border>"#,
                r#"<xf borderId="1"/>"#,
                Format::default(),
                &[REASON_BORDER_EDGES],
            ),
            (
                "edges of two colours",
                r#"<border><left style="thin"><color rgb="FFFF0000"/></left><right style="thin"/><top style="thin"/><bottom style="thin"/></border>"#,
                r#"<xf borderId="1"/>"#,
                Format::default(),
                &[REASON_BORDER_EDGES],
            ),
            (
                "theme border colour",
                r#"<border><left style="thin"><color theme="3"/></left><right style="thin"><color theme="3"/></right><top style="thin"><color theme="3"/></top><bottom style="thin"><color theme="3"/></bottom></border>"#,
                r#"<xf borderId="1"/>"#,
                Format::default(),
                &[REASON_THEME_COLOR],
            ),
            (
                "custom and built-in number formats",
                "",
                r#"<xf numFmtId="164"/>"#,
                Format {
                    number_format: sp("0.0%"),
                    ..Default::default()
                },
                &[],
            ),
            (
                "built-in date",
                "",
                r#"<xf numFmtId="14"/>"#,
                Format {
                    number_format: sp("mm-dd-yy"),
                    ..Default::default()
                },
                &[],
            ),
            (
                "id with no code",
                "",
                r#"<xf numFmtId="200"/>"#,
                Format::default(),
                &[REASON_NO_FORMAT_CODE],
            ),
            (
                "alignment defaults",
                "",
                r#"<xf><alignment horizontal="general" vertical="bottom" wrapText="0"/></xf>"#,
                Format::default(),
                &[],
            ),
            (
                "alignment",
                "",
                r#"<xf><alignment horizontal="centerContinuous" vertical="center" wrapText="1"/></xf>"#,
                Format {
                    align: sp("centerContinuous"),
                    valign: sp("center"),
                    wrap: Some(true),
                    ..Default::default()
                },
                &[],
            ),
            (
                "alignment the schema refuses",
                "",
                r#"<xf><alignment horizontal="middle" vertical="centre"/></xf>"#,
                Format::default(),
                &[REASON_BAD_VALUE],
            ),
            (
                "border style the schema refuses",
                r#"<border><left style="wavy"/><right style="wavy"/><top style="wavy"/><bottom style="wavy"/></border>"#,
                r#"<xf borderId="1"/>"#,
                Format::default(),
                &[REASON_BAD_VALUE],
            ),
            (
                "font out of range",
                "",
                r#"<xf fontId="9"/>"#,
                Format::default(),
                &[REASON_UNREADABLE],
            ),
            (
                "font id not a number",
                "",
                r#"<xf fontId="x"/>"#,
                Format::default(),
                &[REASON_UNREADABLE],
            ),
            (
                "xf does not lex",
                "",
                r#"<xf fontId="0">"#,
                Format::default(),
                &[REASON_UNREADABLE],
            ),
        ];
        for (name, element, xf, want, why) in cases {
            let mut l = base();
            match child_name(element).as_str() {
                "font" => l.fonts.push(element.to_string()),
                "fill" => l.fills.push(element.to_string()),
                "border" => l.borders.push(element.to_string()),
                _ => {}
            }
            l.xfs.push(xf.to_string());
            let (got, got_why) = of(&l, 1);
            assert_eq!(&got, want, "{name}");
            assert_eq!(&got_why, why, "{name}");
        }
    }

    #[test]
    fn of_out_of_range() {
        for xf in [-1, 1, 1 << 30] {
            let (f, why) = of(&base(), xf);
            assert!(f.empty(), "{xf}");
            assert_eq!(why, [REASON_OUT_OF_CELL_XFS], "{xf}");
        }
    }

    #[test]
    fn odd_elements_do_not_panic() {
        for s in [
            "",
            "<font",
            "<font/>",
            "</font>",
            "<font><b",
            "<font>€",
            "<font><color rgb=\"FF€€\"/></font>",
            "<font><color rgb=\"€€FF\"/></font>",
            "<font><b/></font>x",
        ] {
            let mut l = base();
            (l.fonts, l.fills, l.borders) = (
                vec![s.to_string()],
                vec![s.to_string()],
                vec![s.to_string()],
            );
            l.xfs = vec![
                s.to_string(),
                "<xf fontId=\"-1\" numFmtId=\"99999999999\"/>".to_string(),
                "<xf/>".to_string(),
            ];
            for xf in 0..3 {
                of(&l, xf);
            }
            of_dxf(s);
            of_dxf(&format!("<dxf>{s}</dxf>"));
        }
    }

    /// key tells formats apart exactly when a field differs, including a set
    /// false from unset.
    #[test]
    fn keys() {
        let fs = [
            Format::default(),
            Format {
                bold: Some(true),
                ..Default::default()
            },
            Format {
                bold: Some(false),
                ..Default::default()
            },
            Format {
                fill: sp("FF0000"),
                ..Default::default()
            },
            Format {
                color: sp("FF0000"),
                ..Default::default()
            },
            Format {
                border: sp("thin"),
                ..Default::default()
            },
            Format {
                border: sp("thin"),
                border_color: sp("000000"),
                ..Default::default()
            },
        ];
        for (i, a) in fs.iter().enumerate() {
            for (j, b) in fs.iter().enumerate() {
                assert_eq!(a.key() == b.key(), i == j, "{a:?} {b:?}");
            }
        }
        assert_eq!(fs[2].key(), "\0-\0-\0-\0-\0-\0-\0-\0f\0-\0-\0-");
    }
}
