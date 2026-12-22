use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;

/// PageEntry is one Page of pages.xml in stored order: its ID, names,
/// background flags, its PageSheet node (in the pages.xml tree) and the
/// part its Rel points at ("" with a note when the Rel does not resolve).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct PageEntry {
    pub id: u32,
    pub name: String,
    pub name_u: String,
    pub background: bool,
    pub back_page: u32,
    pub has_back: bool,
    pub page_sheet: Option<Node>,
    pub part: String,
}

impl Document {
    /// readPages parses pages.xml (found through the document part's pages
    /// relationship) into entries, in stored order. Two pages sharing an ID
    /// are both kept (Page returns the first; the second is addressed with
    /// its occurrence, page5~2); an entry whose ID does not parse is left
    /// out with a note. A missing or malformed pages part is a note, not an
    /// error. Chunk D1.
    pub(crate) fn read_pages(&self) -> std::result::Result<(), gostd::Error> {
        let Some((root, rels, part)) =
            self.list_root(ooxml_ctypes::REL_PAGES, vsdx_vsd::ELEM_PAGES)?
        else {
            return Ok(());
        };
        let mut seen: HashMap<u32, i64> = HashMap::new();
        for elem in root.elements_seq() {
            if !is_main(elem, vsdx_vsd::ELEM_PAGE) {
                continue;
            }
            let Some(id) = uint_attr(elem, "ID") else {
                self.note(&part, "page id does not parse");
                continue;
            };
            let n = seen.entry(id).or_default();
            *n += 1;
            let at = vsdx_vsd::page_id(id, *n);
            let mut entry = PageEntry {
                id,
                name: string_attr(elem, "Name"),
                name_u: string_attr(elem, "NameU"),
                background: elem
                    .attr("Background")
                    .and_then(|v| vsdx_vsd::bool(&v))
                    .unwrap_or_default(),
                ..PageEntry::default()
            };
            if elem.attr("BackPage").is_some() {
                if let Some(u) = uint_attr(elem, "BackPage") {
                    entry.back_page = u;
                    entry.has_back = true;
                } else {
                    self.note(&at, "back page does not parse");
                }
            }
            entry.page_sheet = child_main(elem, vsdx_vsd::ELEM_PAGE_SHEET);
            entry.part = self.entry_part(rels.as_deref(), elem, &at);
            self.pages.borrow_mut().push(entry);
        }
        Ok(())
    }
}
