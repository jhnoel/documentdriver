use ooxml_tree::Node;

/// frame is an open element of a scan. Namespace bindings live in
/// tree.NSStack, pushed and popped beside these frames by the visitor;
/// the stack is the namespace resolution, these frames are the scan's
/// own per-element state (see internal/xlsx/integrity/scan.go).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Frame {
    pub(crate) local: &'static str,
    pub(crate) main: bool,
    /// this element is inside a subtree the scan ignores
    pub(crate) skipped: bool,
}

/// isText reports whether n carries character data.
pub(crate) fn is_text(n: Node) -> bool {
    matches!(n.kind(), ooxml_tree::Kind::TextNode | ooxml_tree::Kind::CDataNode)
}

/// textAcc accumulates the character data of one element in a buffer kept
/// between elements.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextAcc {
    pub(crate) s: String,
}

impl TextAcc {
    /// reset clears the accumulated text.
    pub(crate) fn reset(&mut self) {
        self.s.clear();
    }

    /// add appends character data to the accumulated text.
    pub(crate) fn add(&mut self, data: &str) {
        self.s.push_str(data);
    }

    /// String returns the accumulated text.
    pub(crate) fn string(&self) -> String {
        self.s.clone()
    }
}
