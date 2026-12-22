use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// WritePage reads one page (or master, for an address master<N>) of
/// input and streams its JSON result to w in the layout Page uses:
/// base, page, name, units, size, orientation, background,
/// background_page, layers, objects, connections, hazards, notes, and
/// a trailing newline. The head, each object and the tail are each
/// marshalled once, through one reused cli.ObjectEncoder, so no
/// output buffer is held and no object is marshalled twice (chunk
/// RM3). An error before output starts keeps its code (not_found,
/// unreadable_target); a marshal or write failure after the page is
/// built is reported as io, as cli.WriteJSON reports it, because
/// every value is a plain Go value and no marshal can fail for one.
pub fn write_page(w: &mut dyn std::io::Write, input: &[u8], base: &str, address: &str, o: &Options) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// writePageJSON streams a built page result to w: the marshalled head
/// (without its closing brace), then the objects one by one, then the
/// marshalled tail (without its opening brace), through one reused
/// cli.ObjectEncoder, each value marshalled once. A marshal or write
/// failure is io, as cli.WriteJSON reports one.
pub(crate) fn write_page_json(w: &mut dyn std::io::Write, head: &PageHeadJSON, tail: &PageTailJSON, objects: &[Rc<vsdx_model::Object>], in_: bool, full: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}
