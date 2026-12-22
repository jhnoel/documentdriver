use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// originalParas returns the input's own bytes of branch i's paragraphs,
/// from its first a:p to its last with whatever lies between, when the
/// text body as the input held it (Object.OriginalTextBody) shows want:
/// a text sent back, within one plan, to what read showed before is
/// written as the input stored it, so the pair writes nothing (R2(b) for
/// a text body), not as a rewrite that merges runs and drops proofing
/// state and a:endParaRPr. body is the branch's text body now; its
/// equations must be the input's, since want numbers them. It returns
/// nil when the input had no such text body or it shows something else.
pub(crate) fn original_paras(o: &dyn Object, i: i64, body: impl Into<Option<Node>>, want: &Body, rels: Option<Rc<dyn Rels>>, gone: &std::collections::BTreeMap<i64, bool>) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}
