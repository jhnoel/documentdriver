use crate::*;
use gostd::Result;
use std::rc::Rc;

/// DebugSetAttr sets an attribute on every element a selector matches in
/// one part. It backs `pptx debug set-attr` and is explicitly unsafe, like
/// xml.set: it bypasses the property codecs, but it is still atomic,
/// declares exactly the objects it changes, and is checked like any other
/// operation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DebugSetAttr {
    /// part name, such as /ppt/slides/slide1.xml
    pub part: String,
    /// see tree.Document.Select
    pub selector: String,
    /// qualified attribute name
    pub attr: String,
    pub value: String,
    /// Matched is the number of elements changed, set by a successful run.
    pub matched: i64,
}

impl Op for DebugSetAttr {
    fn name(&self) -> String {
        "debug.set-attr".into()
    }

    /// apply sets the attribute on every matched element and records the match count.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        self.matched =
            t.ws.raw_set_attr(&self.part, &self.selector, &self.attr, &self.value)?;
        Ok(())
    }
}
