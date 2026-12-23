use crate::*;
use gostd::math::to_int;
use vsdx_inherit::{Resolver, Shape};
use vsdx_sheet::{Key, SheetCell};

/// formatsInto is formats writing into out, whose maps it clears and
/// reuses (a page walk keeps one out for all its shapes: the formats
/// only live until the shape's html is rendered).
pub(crate) fn formats_into(r: &Resolver, s: &Shape, out: &mut vsdx_text::Formats) -> FormatRows {
    out.char.clear();
    out.para.clear();
    let below = r.style_base(Some(s));
    let mut have = FormatRows::default();
    for row in r.rows(Some(s), vsdx_vsd::SECTION_CHARACTER) {
        if row.key.row_ix < 0 {
            continue;
        }
        if row.origin == vsdx_inherit::STYLE {
            have.char.push(row.key.row_ix);
            continue;
        }
        out.char
            .insert(row.key.row_ix, formats_char(r, s, &below, &row.key));
    }
    for row in r.rows(Some(s), vsdx_vsd::SECTION_PARAGRAPH) {
        if row.key.row_ix < 0 {
            continue;
        }
        if row.origin == vsdx_inherit::STYLE {
            have.para.push(row.key.row_ix);
            continue;
        }
        out.para
            .insert(row.key.row_ix, formats_para(r, s, &below, &row.key));
    }
    have
}

/// formatRows is the row IXs of the Character and Paragraph sections a
/// shape has only through its text style, in the resolver's order
/// (rarely any: most shapes' rows are on their own sheet or master).
#[derive(Default)]
pub(crate) struct FormatRows {
    pub(crate) char: Vec<i64>,
    pub(crate) para: Vec<i64>,
}

/// formatsChar builds the character format of one owner row: Style bits
/// against the inherited Style, Strikethru, Size, Color and Font, each
/// shown only when the owner stores it and it differs from the
/// inherited value. A stored value that does not parse, a Themed
/// colour or font, and a font name holding ';' show nothing.
pub(crate) fn formats_char(
    r: &Resolver,
    owner: &Shape,
    below: &Shape,
    row: &Key,
) -> vsdx_text::CharFormat {
    let cells = |name| formats_cells(r, owner, below, &row.with_cell(name));
    let mut f = vsdx_text::CharFormat::default();
    if let Some((own, inh)) = cells("Style")
        && let Some(own) = vsdx_vsd::number(&own.v)
    {
        let own = to_int(own);
        let inh = to_int(inh.and_then(|c| vsdx_vsd::number(&c.v)).unwrap_or_default());
        f.bold = formats_on_off(own & 1 != 0, inh & 1 != 0).into();
        f.italic = formats_on_off(own & 2 != 0, inh & 2 != 0).into();
        f.underline = formats_on_off(own & 4 != 0, inh & 4 != 0).into();
    }
    if let Some((own, inh)) = cells("Strikethru")
        && let Some(own) = formats_bool(&own.v)
    {
        f.strike = formats_on_off(own, inh.is_some_and(|c| formats_is_on(&c.v))).into();
    }
    if let Some((own, inh)) = cells("Size") {
        f.size = formats_shown(&own, inh.as_ref(), formats_points);
    }
    if let Some((own, inh)) = cells("Color") {
        f.color = formats_color(r, &own, inh.as_ref());
    }
    if let Some((own, inh)) = cells("Font") {
        f.font = formats_font(&own, inh.as_ref());
    }
    f
}

/// formatsPara builds the paragraph format of one owner row: HorzAlign,
/// Bullet and BulletStr, the indents and spacings in points, and
/// SpLine, shown only when the owner stores the cell and it differs
/// from the inherited value.
pub(crate) fn formats_para(
    r: &Resolver,
    owner: &Shape,
    below: &Shape,
    row: &Key,
) -> vsdx_text::ParaFormat {
    let cells = |name| formats_cells(r, owner, below, &row.with_cell(name));
    let mut f = vsdx_text::ParaFormat::default();
    if let Some((own, inh)) = cells("HorzAlign") {
        f.align = formats_align(&own, inh.as_ref()).into();
    }
    if let Some((own, inh)) = cells("Bullet") {
        f.bullet = formats_is_on(&own.v) && !inh.is_some_and(|c| formats_is_on(&c.v));
    }
    if let Some((own, inh)) = cells("BulletStr")
        && inh.is_none_or(|c| c.v != own.v)
    {
        f.bullet_char = own.v.into_owned();
    }
    let shown = |name, show: fn(f64) -> String| match cells(name) {
        Some((own, inh)) => formats_shown(&own, inh.as_ref(), show),
        None => String::new(),
    };
    f.margin_left = shown("IndLeft", formats_length);
    f.margin_right = shown("IndRight", formats_length);
    f.indent = shown("IndFirst", formats_length);
    f.space_before = shown("SpBefore", formats_length);
    f.space_after = shown("SpAfter", formats_length);
    f.line_height = shown("SpLine", formats_line_height);
    f
}

/// formatsCells returns the effective cell of owner (the shape whose
/// text is shown) at key, from its own sheet or its master shape
/// (inherit.Resolver.ShapeCell), and the text style chain's cell at key
/// (below is the shape's StyleBase; inherit.Resolver.StyleCell),
/// reporting whether each is present. A cell only a style holds is not
/// present: it is not the shape's formatting.
pub(crate) fn formats_cells(
    r: &Resolver,
    owner: &Shape,
    below: &Shape,
    key: &Key,
) -> Option<(SheetCell, Option<SheetCell>)> {
    let (own, _) = r.shape_cell(Some(owner), key)?;
    Some((own, r.style_cell(Some(below), key)))
}

/// formatsOnOff returns "on" when own is set and inherited is not,
/// "off" when own is clear and inherited is set, and "" when they
/// agree.
pub(crate) fn formats_on_off(own: bool, inh: bool) -> &'static str {
    match (own, inh) {
        (true, false) => "on",
        (false, true) => "off",
        _ => "",
    }
}

/// formatsIsOn reports whether a stored boolean value is set: a number
/// other than zero, or a boolean spelling vsd.Bool accepts.
pub(crate) fn formats_is_on(v: &str) -> bool {
    formats_bool(v).unwrap_or(false)
}

/// formatsBool returns a stored boolean value: a number other than
/// zero, or a boolean spelling vsd.Bool accepts, reporting false when
/// v is neither.
pub(crate) fn formats_bool(v: &str) -> Option<bool> {
    match vsdx_vsd::number(v) {
        Some(n) => Some(n != 0.0),
        None => vsdx_vsd::bool(v),
    }
}

/// formatsInches returns own's value in inches, reporting false when
/// own is not a number or stores the same number as the inherited
/// cell.
pub(crate) fn formats_inches(own: &SheetCell, inh: Option<&SheetCell>) -> Option<f64> {
    let own = vsdx_vsd::number(&own.v)?;
    if inh.and_then(|c| vsdx_vsd::number(&c.v)) == Some(own) {
        None
    } else {
        Some(own)
    }
}

/// formatsShown returns own's value as show spells it, or "" when own
/// is not a number, show has no finite value for it or show spells the inherited value the same way (so
/// Visio's two spellings of 12 pt, 0.16666666666666666 and
/// 0.1666666666666667, count as the same stored value).
pub(crate) fn formats_shown(
    own: &SheetCell,
    inh: Option<&SheetCell>,
    show: fn(f64) -> String,
) -> String {
    let Some(own) = vsdx_vsd::number(&own.v) else {
        return String::new();
    };
    let shown = show(own);
    match inh.and_then(|c| vsdx_vsd::number(&c.v)) {
        Some(inh) if show(inh) == shown => String::new(),
        _ => shown,
    }
}

/// formatsUnit returns v with its unit, or "" when v is not finite (a
/// stored length that is finite in inches can overflow in points).
fn formats_unit(v: f64, unit: &str) -> String {
    if !v.is_finite() {
        return String::new();
    }
    geom::format_num(v) + unit
}

/// formatsPoints returns n inches in points as the character Size
/// shows it ("10").
pub(crate) fn formats_points(n: f64) -> String {
    formats_unit(n * PPI, "")
}

/// formatsLength returns n inches in points with the unit ("18pt"),
/// as the paragraph indents and spacings show it.
pub(crate) fn formats_length(n: f64) -> String {
    formats_unit(n * PPI, "pt")
}

/// formatsLineHeight returns n, a SpLine value, as the HTML shows it:
/// a negative value as a percentage ("120%"), otherwise in points
/// ("14.4pt").
pub(crate) fn formats_line_height(n: f64) -> String {
    if n < 0.0 {
        return formats_unit(-n * 100.0, "%");
    }
    formats_unit(n * PPI, "pt")
}

/// formatsColor returns own's colour resolved through the document,
/// or "" when it does not resolve or resolves to the inherited
/// colour.
pub(crate) fn formats_color(r: &Resolver, own: &SheetCell, inh: Option<&SheetCell>) -> String {
    let Some(hex) = paint_color(r, &own.v) else {
        return String::new();
    };
    match inh.and_then(|c| paint_color(r, &c.v)) {
        Some(inh) if inh == hex => String::new(),
        _ => hex,
    }
}

/// formatsFont returns own's face name, or "" when it is empty,
/// Themed, holds ';' (htmlx.StyleDecls would split it), or stores the
/// same name as the inherited cell. A name holding ';' is left out of
/// the format, with an omission on the object ("font name with ';' not
/// shown") recorded by the caller that owns the object; it is kept on
/// write as every unshown cell.
pub(crate) fn formats_font(own: &SheetCell, inh: Option<&SheetCell>) -> String {
    if own.v == vsdx_vsd::VALUE_THEMED || own.v.contains(';') || inh.is_some_and(|c| c.v == own.v) {
        return String::new();
    }
    own.v.clone().into_owned()
}

/// formatsAlign returns own's HorzAlign as the HTML shows it ("left",
/// "center", "right", "justify"), or "" when it is not a number,
/// stores the same number as the inherited cell, or is outside 0 to 3
/// (Visio's force-justify 4 is kept on write, not shown).
pub(crate) fn formats_align(own: &SheetCell, inh: Option<&SheetCell>) -> &'static str {
    match formats_inches(own, inh) {
        Some(0.0) => "left",
        Some(1.0) => "center",
        Some(2.0) => "right",
        Some(3.0) => "justify",
        _ => "",
    }
}
