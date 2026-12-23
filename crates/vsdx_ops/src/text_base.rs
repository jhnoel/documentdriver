use std::rc::Rc;

/// textBase returns the emit.Base of sh: the stored value each of its
/// Character and Paragraph rows takes from below the shape (its master
/// shape's row of the same IX, else the style chain), the value read
/// compares a row's own cells against. A style sheet stores only row 0
/// of each section, and Visio formats a row past it with the text
/// style's values, so a row above 0 that nothing below stores takes
/// the style chain's row 0: the shape's text style, else its master
/// shape's (inherit.Resolver.StyleBase and StyleCell), the chain Cell
/// walks after the master.
pub(crate) fn text_base(
    r: &Rc<vsdx_inherit::Resolver>,
    sh: Option<&vsdx_inherit::Shape>,
) -> vsdx_emit::Base {
    let below = sh.cloned().unwrap_or_default();
    below.sheet.replace(None);
    let style = r.style_base(sh);
    let r = r.clone();
    Rc::new(move |section, ix, cell| {
        let k = vsdx_sheet::indexed_row_cell(section.to_string(), -1, ix, cell.to_string());
        if let Some((c, _)) = r.cell(Some(&below), &k) {
            return Some(c.v.into_owned());
        }
        if ix > 0 {
            return r.style_cell(Some(&style), &k).map(|c| c.v.into_owned());
        }
        None
    })
}
