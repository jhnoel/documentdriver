use crate::*;

impl Workspace {
    /// DeleteFieldRows deletes the Field section rows of the shape at shape
    /// whose row IX is in ixs, and the Field section itself when no row is
    /// left, so a text.set that drops fields leaves no row an fld could
    /// point at. The field's Text side is the caller's (SetText); this
    /// touches only the shape's own Field section and leaves every other
    /// row. A missing shape is an ErrNotFound error; a shape without a
    /// Field section has nothing to delete. Chunk CC11.
    pub fn delete_field_rows(
        &self,
        shape: &str,
        ixs: &[i64],
    ) -> std::result::Result<(), gostd::Error> {
        if ixs.is_empty() {
            return Ok(());
        }
        let PageShape {
            part,
            node: shape_node,
            ..
        } = self.page_shape(shape)?;
        let Some(section) = find_child(shape_node, vsdx_vsd::ELEM_SECTION, vsdx_vsd::SECTION_FIELD)
        else {
            return Ok(());
        };
        let want: std::collections::HashSet<i64> = ixs.iter().copied().collect();
        let h = self.core.target(&part, shape, &[section]);
        h.remove_children(&ooxml_edit::Path::default(), &mut |c| {
            if !is_elem(c, vsdx_vsd::ELEM_ROW) {
                return false;
            }
            let Some(v) = c.attr("IX") else { return false };
            gostd::strconv::atoi(&v).is_ok_and(|n| want.contains(&n))
        })
        .map_err(wrap_edit)?;
        if !section
            .elements_seq()
            .any(|c| is_elem(c, vsdx_vsd::ELEM_ROW))
        {
            let h = self.core.target(&part, shape, &[shape_node]);
            h.remove_node(section).map_err(wrap_edit)?;
        }
        Ok(())
    }
}
