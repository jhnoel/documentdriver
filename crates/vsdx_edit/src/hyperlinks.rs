use crate::*;

/// HyperlinkRow is one Hyperlink row to write: its row name and the
/// stored V of each cell of vsd.HyperlinkCells, in that order (the
/// booleans as "0" or "1").
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HyperlinkRow {
    pub name: String,
    pub v: [String; 9],
}

impl Workspace {
    /// SetHyperlinks replaces the Hyperlink section of the shape at shape
    /// with rows: the shape's own section (whatever it holds, a Del
    /// section included, and any further one) is replaced by one holding rows in order, each
    /// row with every cell of vsd.HyperlinkCells, or removed when rows is
    /// empty; a shape with no section gets one in schema order. It writes
    /// only the shape's own sheet: the caller refuses a shape whose master
    /// stores Hyperlink rows. A missing shape is an ErrNotFound error.
    pub fn set_hyperlinks(
        &self,
        shape: &str,
        rows: &[HyperlinkRow],
    ) -> std::result::Result<(), gostd::Error> {
        if rows.iter().any(|r| r.name.is_empty()) {
            return Err(gostd::errorf!("vsdx edit: a hyperlink row has no name"));
        }
        let (part, shape_node) = self.shape_for_prop(shape)?;
        let h = self.core.target(&part, shape, &[shape_node]);
        let mut stored: Vec<_> = shape_node
            .elements_seq()
            .filter(|c| is_elem(*c, vsdx_vsd::ELEM_SECTION))
            .filter(|c| c.attr("N").as_deref() == Some(vsdx_vsd::SECTION_HYPERLINK))
            .collect();
        let further = stored.split_off(stored.len().min(1));
        for section in further {
            h.remove_node(section).map_err(wrap_edit)?;
        }
        let old = stored.pop();
        if rows.is_empty() {
            return match old {
                Some(old) => h.remove_node(old).map_err(wrap_edit),
                None => Ok(()),
            };
        }
        let frag = hyperlink_section_fragment(rows);
        let nodes = self
            .parse(shape_node, &frag)
            .map_err(|e| gostd::errorf!(wrap e; "vsdx edit: Hyperlink section: {e}"))?;
        let section = match nodes[..] {
            [n] if is_elem(n, vsdx_vsd::ELEM_SECTION) => n,
            _ => {
                return Err(gostd::errorf!(
                    "vsdx edit: Hyperlink fragment is not a single Section element"
                ));
            }
        };
        if let Some(old) = old {
            return h.replace_with(old, section).map_err(wrap_edit);
        }
        let pos = self
            .core
            .slot_end(
                shape_node,
                "v:Shape",
                &vsdx_ns().name(vsdx_vsd::ELEM_SECTION),
                true,
                None,
                None,
            )
            .map_err(wrap_edit)?;
        self.core
            .insert(&part, pos, section, &[])
            .map_err(wrap_edit)
    }
}

/// hyperlinkSectionFragment returns the Hyperlink Section holding rows
/// as XML, each Row named by its name with one Cell per entry of
/// vsd.HyperlinkCells.
pub(crate) fn hyperlink_section_fragment(rows: &[HyperlinkRow]) -> Vec<u8> {
    let mut b = format!("<Section N='{}'>", vsdx_vsd::SECTION_HYPERLINK);
    for r in rows {
        b.push_str(&format!(
            "<Row N='{}'>",
            ooxml_xmlscan::escape_attr(&r.name, b'\'')
        ));
        for (cell, v) in vsdx_vsd::HYPERLINK_CELLS.iter().zip(&r.v) {
            b.push_str(&prop_cell_fragment(cell, v, ""));
        }
        b.push_str("</Row>");
    }
    b.push_str("</Section>");
    b.into_bytes()
}
