use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// StyleSheet is one StyleSheet of document.xml: its ID, names, the
/// parent style IDs of its three categories (absent parents are
/// HasLine etc. false) and its node, whose cells and sections the
/// inheritance resolver reads.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StyleSheet {
    pub id: u32,
    pub name: String,
    pub name_u: String,
    pub line_style: u32,
    pub fill_style: u32,
    pub text_style: u32,
    pub has_line: bool,
    pub has_fill: bool,
    pub has_text: bool,
    pub node: Node,
}

impl Document {
    /// readStyles reads document.xml's StyleSheets, FaceNames (NameU in
    /// order) and Colors (ColorEntry IX and RGB). A StyleSheet whose ID
    /// repeats, or a ColorEntry whose IX repeats or is below 24, is left out
    /// with a note. Chunk D3.
    pub(crate) fn read_styles(&self, root: impl Into<Option<Node>>) {
        todo!()
    }

    /// readCustom sets Recalc from docProps/custom.xml's RecalcDocument
    /// property (found through the package relationships). Chunk D3.
    pub(crate) fn read_custom(&self) {
        todo!()
    }
}
