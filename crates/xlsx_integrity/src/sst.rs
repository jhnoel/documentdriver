use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// sstScan reads the shared strings with the streaming tokenizer. It
/// counts the si items, finds over-long ones and, for the indexes in want,
/// collects their text (the t of an item and of its runs, never rPh).
#[derive(Clone)]
pub(crate) struct SstScan {
    pub(crate) f: Rc<Findings>,
    pub(crate) part: String,
    pub(crate) want: std::collections::BTreeMap<i64, ()>,
    pub(crate) text: std::collections::BTreeMap<i64, String>,
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) frames: Vec<Frame>,
    pub(crate) skip: i64,
    /// si seen
    pub(crate) n: i64,
    pub(crate) unique: String,
    pub(crate) has_u: bool,
    /// the open si
    pub(crate) in_si: bool,
    pub(crate) in_r_ph: bool,
    pub(crate) cur: String,
    pub(crate) cur_len: i64,
    pub(crate) keep: bool,
}

impl ooxml_tree::Visitor for SstScan {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl SstScan {
    /// Start handles a shared-strings start element and prepares the current string item, returning nil.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End closes a shared-string item, checking its length and storing wanted text, returning nil.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf accumulates a shared-string item's t text and its length, returning nil.
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// scanSST scans the shared strings text. It returns the number of items
/// (-1 when the part does not scan) and the texts of the indexes in want.
pub(crate) fn scan_sst(f: &Rc<Findings>, part: &str, src: &str, want: &std::collections::BTreeMap<i64, ()>) -> (i64, std::collections::BTreeMap<i64, String>) {
    todo!()
}
