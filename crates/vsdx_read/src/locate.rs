use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PageInfo locates one page: its stored order, which is also its PDF
/// page in LibreOffice's export, and its size in points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageInfo {
    /// the page address, "page0"
    pub page: String,
    /// 0-based PDF page index, the page's stored order
    pub index: i64,
    /// pages in stored order
    pub count: i64,
    /// the page is a background page
    pub background: bool,
    /// page size in points
    pub w: f64,
    pub h: f64,
}

/// Locate maps address to its PageInfo. LibreOffice exports every page,
/// background pages included, in pages.xml order (measured on V8: page0
/// is PDF page 1 composited with its background page3, page1 is PDF
/// page 2, and page3 is PDF page 3 on its own), so the index is the
/// 0-based PDF page number. A non-page or unknown address is not_found
/// at --page; a page whose size cannot be derived is an error; a page
/// that cannot be read (its part is missing or not well formed) is
/// unreadable_target at --page, as read refuses it, so a caller that
/// renders the page refuses it before any rendering.
pub fn locate(input: &[u8], address: &str) -> std::result::Result<PageInfo, gostd::Error> {
    todo!()
}

/// PageModel returns the read model of one page (or master) of input,
/// with its objects kept by o.IDs and o.Region, as Page shows them but
/// without the JSON. An unknown address is not_found; a page that
/// cannot be read is unreadable_target at --page (at --master for a
/// master), as Page reports it.
pub fn page_model(input: &[u8], address: &str, o: &Options) -> std::result::Result<Option<Rc<vsdx_model::Page>>, gostd::Error> {
    todo!()
}
