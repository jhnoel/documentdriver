use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NewSlidePlaceholders returns the placeholders of the layout (a
/// p:sldLayout root) that a slide made from it gets, in order: the p:sp
/// children of its shape tree with a p:ph, except the date, footer,
/// slide number and header placeholders (dt, ftr, sldNum, hdr).
pub fn new_slide_placeholders(layout: impl Into<Option<Node>>) -> Vec<Node> {
    todo!()
}

/// PlaceholderHasText reports whether a new slide's placeholder of type
/// t (as p:ph writes it, "" for none) gets a text body: every type but
/// picture, media, table, chart, SmartArt and clip art.
pub fn placeholder_has_text(t: &str) -> bool {
    todo!()
}

/// ListRIDs returns the relationship ids (r:id) of the p:<item>
/// children of root's p:<list> child, in order: the masters of a
/// presentation (sldMasterIdLst, sldMasterId) or the layouts of a master
/// (sldLayoutIdLst, sldLayoutId). An entry without one is skipped.
pub fn list_rids(root: impl Into<Option<Node>>, list: &str, item: &str) -> Vec<String> {
    todo!()
}
