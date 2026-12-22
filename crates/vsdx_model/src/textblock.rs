use crate::*;
use std::rc::Rc;
use vsdx_inherit::{Origin, Resolver, Shape};
use vsdx_place::Frame;
use vsdx_sheet::SheetCell;

/// textBlockMargins are the margin cells in TextBlockInfo.Margins order.
pub(crate) const TEXT_BLOCK_MARGINS: [&str; 4] =
    ["LeftMargin", "TopMargin", "RightMargin", "BottomMargin"];

/// textBlockCells reads one object's text block cells: the effective
/// cell of name, with Local set when the shape or its master stores it
/// and best the most inherited origin read so far.
pub(crate) struct TextBlockCells<'a> {
    pub(crate) r: &'a Resolver,
    pub(crate) s: &'a Shape,
    pub(crate) local: bool,
    pub(crate) best: vsdx_inherit::Origin,
}

impl TextBlockCells<'_> {
    /// cell returns the effective cell name and whether a sheet stores it.
    pub(crate) fn cell(&mut self, name: &'static str) -> Option<SheetCell> {
        let (v, origin) = self.r.cell(Some(self.s), &vsdx_sheet::shape_cell(name))?;
        if origin == vsdx_inherit::LOCAL || origin == vsdx_inherit::MASTER {
            self.local = true;
        }
        self.best = box_origin(&[self.best, origin]);
        Some(v)
    }
}

/// textBoxCells are the text transform cells; storing any of them
/// places the block (TextBlockInfo.Box).
pub(crate) const TEXT_BOX_CELLS: [&str; 7] = [
    "TxtPinX",
    "TxtPinY",
    "TxtWidth",
    "TxtHeight",
    "TxtLocPinX",
    "TxtLocPinY",
    "TxtAngle",
];

/// textBlockBox sets tb.Box when the shape or its master stores a text
/// transform cell: place.TextBox of its effective cells, the frame the
/// drawing uses. A shape whose own transform is not derived
/// shows no box. An effective text transform cell whose value is not a
/// number (TxtWidth stored as TEXTWIDTH(TheText) with no value, which
/// Visio computes on open) leaves the box out with text_block.box in
/// omitted: its default formula would stand in for a value Visio
/// computes otherwise.
#[allow(clippy::too_many_arguments)]
pub(crate) fn text_block_box(
    o: &Object,
    tb: &TextBlockInfo,
    c: &mut TextBlockCells,
    r: &Resolver,
    s: &Shape,
    t: &ShapeTransform,
    f: Frame,
    page_h: f64,
) {
    let mut stored = false;
    let mut bad = None;
    for name in TEXT_BOX_CELLS {
        let Some((cell, origin)) = r.cell(Some(s), &vsdx_sheet::shape_cell(name)) else {
            continue;
        };
        if [
            vsdx_inherit::LOCAL,
            vsdx_inherit::INHERITED,
            vsdx_inherit::MASTER,
        ]
        .contains(&origin)
        {
            stored = true;
        }
        if bad.is_none() && vsdx_vsd::number(&cell.v).is_none() {
            bad = Some(cell.v);
        }
    }
    if !stored {
        return;
    }
    if let Some(bad) = bad {
        text_block_omit(o, "box", &bad);
        c.local = true;
        return;
    }
    let Ok(t) = t else {
        return;
    };
    tb.box_
        .set(vsdx_place::text_box(text_cells(r, s, t), t, f, page_h));
    tb.has_box.set(true);
    c.local = true;
}

/// textBlockOmit records that member of the text block, stored as v,
/// is not shown.
pub(crate) fn text_block_omit(o: &Object, member: &str, v: &str) {
    let reason = if v == vsdx_vsd::VALUE_THEMED {
        "themed value not derived"
    } else {
        "not a number"
    };
    omit(o, format!("text_block.{member}"), reason);
}

/// textBlockInfoOf sets o.TextBlock on a shape, group or connector from
/// its effective VerticalAlign, margin cells and TextBkgnd and
/// TextBkgndTrans (docs/contract.md §3, Text blocks): VerticalAlign 0,
/// 1, 2 as top, middle, bottom; margins in points (all four, or none);
/// TextBkgnd through vsd.TextBackground, an index resolved by the
/// document's colours. It is set when the shape or its master stores
/// one of the cells (Local; values from the style sheets alone are
/// not the object's, as the HTML shows only the object's own
/// formatting), or, with all (Options.Draw or Full), on an object with
/// text. The origin is in origins.text_block when Local. A member that
/// is themed or does not parse is left out with text_block.<member> in
/// omitted, and one no sheet stores is left out silently.
pub(crate) fn text_block_info_of(
    o: &Object,
    r: &Resolver,
    s: &Shape,
    t: &ShapeTransform,
    f: Frame,
    page_h: f64,
    all: bool,
) {
    if o.kind != SHAPE && o.kind != GROUP && o.kind != CONNECTOR {
        return;
    }
    let mut tb = TextBlockInfo::default();
    let mut c = TextBlockCells {
        r,
        s,
        local: false,
        best: Origin::default(),
    };
    if let Some(v) = c.cell(vsdx_vsd::CELL_VERTICAL_ALIGN) {
        let n = vsdx_vsd::number(&v.v);
        let align = [(0.0, "top"), (1.0, "middle"), (2.0, "bottom")]
            .into_iter()
            .find(|(at, _)| n == Some(*at));
        match align {
            Some((_, align)) => {
                tb.v_align = align.into();
                tb.has_v_align = true;
            }
            None => text_block_omit(o, "valign", &v.v),
        }
    }
    let mut got = 0;
    for (margin, name) in tb.margins.iter_mut().zip(TEXT_BLOCK_MARGINS) {
        let Some(v) = c.cell(name) else {
            continue;
        };
        match vsdx_vsd::number(&v.v) {
            Some(n) => {
                *margin = n * PPI;
                got += 1;
            }
            None => text_block_omit(o, "margins", &v.v),
        }
    }
    tb.has_margins = got == 4;
    if let Some(v) = c.cell(vsdx_vsd::CELL_TEXT_BKGND) {
        let bg = vsdx_vsd::text_background(&v.v).and_then(|(none, hex, index)| {
            if index >= 0 {
                Some((none, paint_color(r, &index.to_string())?))
            } else {
                Some((none, hex))
            }
        });
        match bg {
            None => text_block_omit(o, "background", &v.v),
            Some((true, _)) => {
                tb.has_bg = true;
                tb.bg_none = true;
            }
            Some((false, hex)) => {
                tb.has_bg = true;
                tb.bg_hex = hex;
                if let Some(t) = c.cell(vsdx_vsd::CELL_TEXT_BKGND_TRANS) {
                    match vsdx_vsd::number(&t.v) {
                        Some(n) => tb.bg_trans = n * 100.0,
                        None => {
                            text_block_omit(o, "background", &t.v);
                            tb.has_bg = false;
                        }
                    }
                }
            }
        }
    }
    text_block_box(o, &tb, &mut c, r, s, t, f, page_h);
    tb.local = c.local;
    let empty = !tb.has_v_align && !tb.has_margins && !tb.has_bg && !tb.has_box.get();
    if (!tb.local && !(all && o.has_text.get())) || empty {
        return;
    }
    let local = tb.local;
    o.text_block.replace(Some(Rc::new(tb)));
    if local {
        // Only a shown text block has an origin (read shows it only when
        // local).
        set_origin(o, "text_block", c.best);
    }
}
