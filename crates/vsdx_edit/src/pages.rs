use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// AddPage adds a page: its entry (emit.PageXML) in pages.xml after the
    /// page after (appended when ""), its part (emit.PageContentsXML) at the
    /// next free visio/pages/page<n>.xml with one Override and one
    /// relationship. It returns the page's address. Chunk E2.
    pub fn add_page(&self, entry: Option<&mut dyn FnMut(&str) -> std::result::Result<Vec<u8>, gostd::Error>>, after: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// RenamePage sets a page's Name and NameU; a name another page has
    /// (ignoring case) is refused. Chunk E2.
    pub fn rename_page(&self, page: &str, name: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// findPageElem returns the dup-th Page with stored ID id in root (the
/// root's Page children, in stored order), or nil.
pub(crate) fn find_page_elem(root: Node, id: u32, dup: i64) -> Option<Node> {
    todo!()
}

impl Workspace {
    /// pagesRoot returns the root of the pages.xml working tree, reporting
    /// target unreadable when the part is missing, malformed or not a Pages
    /// part.
    pub(crate) fn pages_root_(&self, target: &str) -> std::result::Result<Option<Node>, gostd::Error> {
        todo!()
    }
}

/// nextPagePart returns the next free part name dir/page<n>.xml (n from
/// 1) that the package does not hold.
pub(crate) fn next_page_part(pkg: &opc::Package, dir: &str) -> String {
    todo!()
}

impl Workspace {
    /// SetPageBackground sets the Background and BackPage attributes of
    /// the Page element of page (docs/contract.md §3, Background pages):
    /// background, when not nil, writes Background='1' or removes it;
    /// clearBack removes BackPage; back, when not nil, writes BackPage as
    /// that page ID. The document's page entries follow.
    pub fn set_page_background(&self, page: &str, background: Option<&bool>, back: Option<&u32>, clear_back: bool) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// PagesRoot returns the Pages element of the working pages part, for
    /// callers that read page attributes without opening the document.
    pub fn pages_root(&self) -> std::result::Result<Option<Node>, gostd::Error> {
        todo!()
    }
}
