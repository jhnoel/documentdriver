use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ExtLstFormulas walks an extLst element's markup (xml) and passes the
/// text of every element whose local name is f, decoded (a CDATA
/// section's content as it is), to fn; where fn returns other text, an
/// edit replacing that text node with it escaped is returned. fn's error
/// stops the walk and is returned. Errors: markup xmlscan cannot lex and
/// unbalanced tags.
pub fn ext_lst_formulas(xml: &str, fn_: &mut dyn FnMut(&str) -> std::result::Result<String, gostd::Error>) -> std::result::Result<Vec<ooxml_xmlscan::Edit>, gostd::Error> {
    todo!()
}
