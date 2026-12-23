use ooxml_tree::{Kind, ScanNode};

/// frame is an open element of a scan: its local name and whether the
/// scan ignores its subtree. Namespace bindings live in tree.NSStack,
/// pushed and popped beside these frames by the visitor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Frame<'a> {
    pub(crate) local: &'a str,
    /// this element started a subtree the scan ignores
    pub(crate) skipped: bool,
    /// the default namespace in the element is the main one
    pub(crate) default_main: bool,
}

/// utf16Len is the length of s in UTF-16 code units, Excel's character
/// count.
pub(crate) fn utf16_len(s: &str) -> i64 {
    s.chars().map(|c| c.len_utf16() as i64).sum()
}

/// isText reports whether n is character data.
pub(crate) fn is_text(n: ScanNode) -> bool {
    matches!(n.kind(), Kind::TextNode | Kind::CDataNode)
}
