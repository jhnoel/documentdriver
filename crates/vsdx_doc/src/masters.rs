use crate::*;
use ooxml_tree::Node;

/// MasterEntry is one Master of masters.xml in stored order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct MasterEntry {
    pub id: u32,
    pub name: String,
    pub name_u: String,
    pub unique_id: String,
    pub base_id: String,
    pub hidden: bool,
    pub part: String,
    /// PageSheet is the Master's PageSheet in masters.xml (nil when
    /// the Master stores none): the frame a master is shown in, its
    /// PageWidth and PageHeight giving the page height (chunk NW).
    pub page_sheet: Option<Node>,
}

impl Document {
    /// readMasters parses masters.xml into entries, in stored order, as
    /// readPages does for pages (two masters sharing an ID are both kept;
    /// an entry whose ID does not parse is left out with a note, and a
    /// missing or malformed masters part is a note, not an error). A
    /// document with no masters relationship has no masters and no note.
    /// Chunk D1.
    pub(crate) fn read_masters(&self) -> std::result::Result<(), gostd::Error> {
        let Some((root, rels, part)) =
            self.list_root(ooxml_ctypes::REL_MASTERS, vsdx_vsd::ELEM_MASTERS)?
        else {
            return Ok(());
        };
        for elem in root.elements_seq() {
            if !is_main(elem, vsdx_vsd::ELEM_MASTER) {
                continue;
            }
            let Some(id) = uint_attr(elem, "ID") else {
                self.note(&part, "master id does not parse");
                continue;
            };
            let entry = MasterEntry {
                id,
                name: string_attr(elem, "Name"),
                name_u: string_attr(elem, "NameU"),
                unique_id: string_attr(elem, "UniqueID"),
                base_id: string_attr(elem, "BaseID"),
                hidden: elem
                    .attr("Hidden")
                    .and_then(|v| vsdx_vsd::bool(&v))
                    .unwrap_or_default(),
                page_sheet: child_main(elem, vsdx_vsd::ELEM_PAGE_SHEET),
                part: self.entry_part(rels.as_deref(), elem, &vsdx_vsd::master_id(id)),
            };
            self.masters.borrow_mut().push(entry);
        }
        Ok(())
    }
}
