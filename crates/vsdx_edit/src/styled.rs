use crate::*;
use ooxml_xmlscan::{AttrEdit, attrs, edit_tag, next};
use std::borrow::Cow;

impl Workspace {
    /// styled is frag, one new Shape or Page element, with a style of its
    /// first tag, or of a page's sheet, that the drawing has no style sheet for put on style sheet 0, which
    /// every other one inherits from, or left out when there is no 0 either:
    /// the attributes are optional (MS-VSDX, ShapeSheet_Type).
    pub(crate) fn styled<'a>(&self, frag: &'a [u8]) -> gostd::Result<Cow<'a, [u8]>> {
        let styles = self.doc.styles.borrow();
        let Ok(text) = std::str::from_utf8(frag) else {
            return Ok(Cow::Borrowed(frag));
        };
        let mut tag = next(text, 0)?;
        if tag.is_element() && tag.name(text) == vsdx_vsd::ELEM_PAGE {
            tag = next(text, tag.end)?;
        }
        if !tag.is_element() {
            return Ok(Cow::Borrowed(frag));
        }
        let edits: Vec<AttrEdit> = attrs(text, tag)
            .filter(|a| ["LineStyle", "FillStyle", "TextStyle"].contains(&a.name(text)))
            .filter(|a| (a.value(text).parse()).is_ok_and(|id: u32| !styles.contains_key(&id)))
            .map(|a| AttrEdit {
                name: a.name(text).to_string(),
                value: "0".to_string(),
                remove: !styles.contains_key(&0),
            })
            .collect();
        if edits.is_empty() {
            return Ok(Cow::Borrowed(frag));
        }
        let head = edit_tag(text, tag, &edits)?;
        let before = &frag[..tag.start as usize];
        let rest = &frag[tag.end as usize..];
        Ok(Cow::Owned([before, head.as_bytes(), rest].concat()))
    }
}
