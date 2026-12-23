use crate::*;
use geom::Affine;
use gostd::math::to_int;
use std::collections::HashMap;
use std::rc::Rc;
use vsdx_inherit::{Resolver, Shape};
use vsdx_place::{Frame, TextCells, Transform};
use vsdx_sheet::{Key, SheetCell};

/// TextBlock is an object's text placed for drawing: Frame maps the
/// block's own space (points, y down, origin at its top-left corner, W
/// by H) to the view; Margin is left, top, right and bottom in points;
/// VAlign is "top", "middle" or "bottom"; Paras are the paragraphs with
/// their effective formatting (after master, style and theme
/// inheritance), unlike the HTML read shows, which carries only what
/// the shape itself stores.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBlock {
    pub frame: geom::Affine,
    pub w: f64,
    pub h: f64,
    pub margin: [f64; 4],
    pub v_align: String,
    /// Whether the text is written top to bottom (TextDirection 1).
    pub vertical: bool,
    pub paras: Vec<TextPara>,
}

/// TextPara is one paragraph: Align "left", "center", "right" or
/// "justify", Bullet the bullet text ("" for none), LineSpacing the
/// line height as a multiple of the font size (SpLine as a negative
/// percentage; 0 when single or in points) and its runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextPara {
    pub align: String,
    pub bullet: String,
    pub line_spacing: f64,
    pub runs: Vec<TextRun>,
}

/// TextRun is a stretch of text under one effective character style,
/// or a line break (Br).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub br: bool,
    pub style: CharStyle,
}

/// CharStyle is a run's effective character formatting: Font the face
/// name ("" when not derived or themed), Size in points (0 when not
/// derived), Color "#RRGGBB" ("" when not derived) and the style bits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharStyle {
    pub font: String,
    pub size: f64,
    pub color: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}

/// textBlockOf sets d.Text from the shape's text (the Text it shows,
/// as textOf reads it) and its effective text block cells. A text block
/// cell that no sheet stores takes the value of Visio's default formula
/// (the block is the shape's box, its pin at the centre); a margin or
/// vertical alignment that is not derived is 0 or middle, with a note.
pub(crate) fn text_block_of(
    d: &Drawing,
    r: &Resolver,
    s: &Shape,
    t: &Transform,
    f: Frame,
    page_h: f64,
) {
    let (Some(node), _) = r.text(Some(s)) else {
        return;
    };
    let (body, _) = vsdx_text::parse(node);
    let (frame, w, h) = text_frame(r, s, t, f, page_h);
    if !finite(&[w, h, frame.a, frame.b, frame.c, frame.d, frame.e, frame.f]) {
        d.notes
            .borrow_mut()
            .push("text not drawn: its box is not finite".into());
        return;
    }
    let mut tb = TextBlock {
        w,
        h,
        frame,
        v_align: "middle".into(),
        vertical: shape_number(r, s, vsdx_vsd::CELL_TEXT_DIRECTION) == Some(1.0),
        ..TextBlock::default()
    };
    for (margin, name) in tb.margin.iter_mut().zip(TEXT_BLOCK_MARGINS) {
        match shape_number(r, s, name).filter(|v| finite(&[v * PPI])) {
            Some(v) => *margin = v * PPI,
            None => d
                .notes
                .borrow_mut()
                .push(format!("{name} not derived: 0 used")),
        }
    }
    match shape_number(r, s, vsdx_vsd::CELL_VERTICAL_ALIGN) {
        Some(0.0) => tb.v_align = "top".into(),
        Some(2.0) => tb.v_align = "bottom".into(),
        Some(_) => {}
        None => d
            .notes
            .borrow_mut()
            .push("VerticalAlign not derived: middle used".into()),
    }
    let chars = row_keys(r, s, vsdx_vsd::SECTION_CHARACTER);
    let paras = row_keys(r, s, vsdx_vsd::SECTION_PARAGRAPH);
    let mut styles: HashMap<i64, CharStyle> = HashMap::new();
    for p in body.paras {
        let mut tp = effective_para(r, s, paras.get(&p.pp.max(0)));
        for run in p.runs {
            if run.br {
                tp.runs.push(TextRun {
                    br: true,
                    ..TextRun::default()
                });
                continue;
            }
            let ix = run.cp.max(0);
            let style = styles
                .entry(ix)
                .or_insert_with(|| effective_char(r, s, chars.get(&ix)))
                .clone();
            tp.runs.push(TextRun {
                text: run.text,
                br: false,
                style,
            });
        }
        tb.paras.push(tp);
    }
    d.text.replace(Some(Rc::new(tb)));
}

/// textCells returns the effective text transform cells of the shape
/// (place.TextCells); a cell no sheet stores takes the value of
/// Visio's default formula (place.DefaultText).
pub(crate) fn text_cells(r: &Resolver, s: &Shape, t: &Transform) -> TextCells {
    let mut c = vsdx_place::default_text(t);
    let num = |name, def| shape_number(r, s, name).unwrap_or(def);
    c.w = num(vsdx_vsd::CELL_TXT_WIDTH, c.w);
    c.h = num(vsdx_vsd::CELL_TXT_HEIGHT, c.h);
    c.pin_x = num(vsdx_vsd::CELL_TXT_PIN_X, c.pin_x);
    c.pin_y = num(vsdx_vsd::CELL_TXT_PIN_Y, c.pin_y);
    c.loc_pin_x = num(vsdx_vsd::CELL_TXT_LOC_PIN_X, c.w / 2.0);
    c.loc_pin_y = num(vsdx_vsd::CELL_TXT_LOC_PIN_Y, c.h / 2.0);
    c.angle = num(vsdx_vsd::CELL_TXT_ANGLE, 0.0);
    c
}

/// textFrame returns the frame of the shape's text block and its width
/// and height in points (place.TextFrame of its effective cells).
pub(crate) fn text_frame(
    r: &Resolver,
    s: &Shape,
    t: &Transform,
    f: Frame,
    page_h: f64,
) -> (Affine, f64, f64) {
    vsdx_place::text_frame(text_cells(r, s, t), t, f, page_h)
}

/// rowKeys maps the row IX of each effective row of section to its key.
pub(crate) fn row_keys(r: &Resolver, s: &Shape, section: &str) -> HashMap<i64, Key> {
    let mut out = HashMap::new();
    for row in r.rows(Some(s), section) {
        if row.key.row_ix >= 0 {
            out.entry(row.key.row_ix).or_insert(row.key);
        }
    }
    out
}

/// rowCell returns the effective cell name of row k; a row the shape
/// has no key for (k zero) has no cells.
pub(crate) fn row_cell(
    r: &Resolver,
    s: &Shape,
    k: Option<&Key>,
    name: &'static str,
) -> Option<SheetCell> {
    r.cell(Some(s), &k?.with_cell(name)).map(|(c, _)| c)
}

/// rowEffective returns the effective cell name of row k as
/// inherit.Resolver.Effective gives it, a Themed cell's theme value
/// included; a row the shape has no key for (k zero) has no cells.
pub(crate) fn row_effective(
    r: &Resolver,
    s: &Shape,
    k: Option<&Key>,
    name: &'static str,
) -> Option<SheetCell> {
    let (c, _, ok, _) = r.effective(Some(s), &k?.with_cell(name));
    ok.then_some(c)
}

/// effectiveChar returns the effective style of Character row k.
pub(crate) fn effective_char(r: &Resolver, s: &Shape, k: Option<&Key>) -> CharStyle {
    let number = |name| row_cell(r, s, k, name).and_then(|c| vsdx_vsd::number(&c.v));
    let mut cs = CharStyle::default();
    if let Some(c) = row_effective(r, s, k, vsdx_vsd::CELL_CHAR_FONT)
        && c.v != vsdx_vsd::VALUE_THEMED
    {
        cs.font = gostd::strings::trim_space(&c.v).into();
    }
    if let Some(v) = number(vsdx_vsd::CELL_CHAR_SIZE)
        && v > 0.0
        && finite(&[v * PPI])
    {
        cs.size = v * PPI;
    }
    if let Some(hex) =
        row_effective(r, s, k, vsdx_vsd::CELL_CHAR_COLOR).and_then(|c| paint_color(r, &c.v))
    {
        cs.color = hex;
    }
    if let Some(v) = number(vsdx_vsd::CELL_CHAR_STYLE) {
        let bits = to_int(v);
        cs.bold = bits & 1 != 0;
        cs.italic = bits & 2 != 0;
        cs.underline = bits & 4 != 0;
    }
    cs.strike = row_cell(r, s, k, vsdx_vsd::CELL_CHAR_STRIKE).is_some_and(|c| formats_is_on(&c.v));
    cs
}

/// effectivePara returns the effective formatting of Paragraph row k,
/// without runs.
pub(crate) fn effective_para(r: &Resolver, s: &Shape, k: Option<&Key>) -> TextPara {
    let number = |name| row_cell(r, s, k, name).and_then(|c| vsdx_vsd::number(&c.v));
    let mut tp = TextPara {
        align: "center".into(),
        ..TextPara::default()
    };
    match number(vsdx_vsd::CELL_PARA_HORZ_ALIGN) {
        Some(0.0) => tp.align = "left".into(),
        Some(2.0) => tp.align = "right".into(),
        Some(3.0 | 4.0) => tp.align = "justify".into(),
        _ => {}
    }
    if row_cell(r, s, k, vsdx_vsd::CELL_PARA_BULLET).is_some_and(|c| formats_is_on(&c.v)) {
        let own = row_cell(r, s, k, vsdx_vsd::CELL_PARA_BULLET_STR)
            .map(|b| b.v)
            .filter(|v| !v.is_empty());
        tp.bullet = own.unwrap_or_else(|| "•".into()).into_owned();
    }
    if let Some(v) = number(vsdx_vsd::CELL_PARA_SP_LINE)
        && v < 0.0
        && finite(&[v * 100.0])
    {
        tp.line_spacing = -v;
    }
    tp
}
