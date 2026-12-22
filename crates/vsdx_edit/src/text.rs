use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrNoInputText is returned by RestoreText for a shape whose input
    /// text parts were not recorded: the plan made the shape, or changed
    /// its text parts before its first SetText.
    pub fn err_no_input_text = "vsdx edit: the shape's input text is not recorded"
}

/// textOriginal is what one shape of the input held of its text before
/// the plan's first SetText on it: its text parts (Character and
/// Paragraph sections and Text, isTextPart) in document order, and for
/// each the node that followed it and the node that preceded it (any
/// kind, whitespace included; nil at either end).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TextOriginal {
    pub(crate) parts: Vec<Node>,
    pub(crate) next: Vec<Node>,
    pub(crate) prev: Vec<Node>,
}

/// isTextPart reports whether e is one of the elements SetText
/// replaces: a Character or Paragraph Section, or the Text.
pub(crate) fn is_text_part(e: impl Into<Option<Node>>) -> bool {
    todo!()
}

impl Workspace {
    /// noteText records the text parts of shape node of part before the
    /// plan's first SetText on it, when node is of the input and each of
    /// its text parts is the input's, unchanged. Later calls change
    /// nothing.
    pub(crate) fn note_text(&self, part: &str, node: Node) {
        todo!()
    }

    /// InputShape returns the shape at shape as the input stored it: an
    /// element parsed from its input bytes, detached, and false when the
    /// plan made the shape. A missing shape is an ErrNotFound error.
    pub fn input_shape(&self, shape: &str) -> std::result::Result<Option<Option<Node>>, gostd::Error> {
        todo!()
    }

    /// InputSheet returns the shape or page sheet el of part as the input
    /// stored it: an element parsed from its input bytes, detached, and
    /// false when the plan made it or it is not of the input.
    pub fn input_sheet(&self, part: &str, el: Node) -> std::result::Result<Option<Option<Node>>, gostd::Error> {
        todo!()
    }

    /// RestoreText puts back the input's text parts of the shape at shape
    /// (the Character and Paragraph sections and the Text SetText records
    /// before its first change): it removes the shape's text parts now, and
    /// inserts a copy of each input part, made from its input bytes, where
    /// the input had it: before the node that followed it, else after the
    /// node that preceded it, else at the end of its slot. With nothing else
    /// of the shape changed, the shape reads byte for byte as the input's.
    /// It fails with ErrNoInputText when the shape's input text was not
    /// recorded (SetText never ran on it, or could not record it).
    pub fn restore_text(&self, shape: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// textPos returns where the i-th input text part of rec goes back into
    /// shape node: before the node that followed it in the input (its copy,
    /// when that was a text part put back already), else just after the
    /// node that preceded it, when either is still in node, else at the end
    /// of its slot in child order.
    pub(crate) fn text_pos(&self, node: Node, rec: &TextOriginal, i: i64, copies: &std::collections::HashMap<Node, Node>) -> std::result::Result<ooxml_edit::Position, gostd::Error> {
        todo!()
    }

    /// ReplaceText replaces only a shape's own Text with text (one Text
    /// element), or puts text at the end of the Text slot when the shape
    /// has none (it showed its master's text); its Character and Paragraph
    /// sections stay where and as they are stored. It records the shape's
    /// input text parts first, as SetText does, so RestoreText can put them
    /// back. text.replace writes through it: the replace changes nothing
    /// but the text.
    pub fn replace_text(&self, shape: &str, text: &[u8]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// InputTextShape is InputShape for text.replace: it finds the shape
    /// through the page's shape index, the lookup SetText and ReplaceText
    /// use, so a page-wide replace looks each shape up in constant time.
    pub fn input_text_shape(&self, shape: &str) -> std::result::Result<Option<Option<Node>>, gostd::Error> {
        todo!()
    }

    /// textShape returns the part and the node of the page shape at shape
    /// (a shape address, not a master's), through the page's shape index;
    /// a missing shape is an ErrNotFound error.
    pub(crate) fn text_shape(&self, shape: &str) -> std::result::Result<(String, Node), gostd::Error> {
        todo!()
    }

    /// parseText parses text, in the scope of shapeNode, as the one Text
    /// element it must be; empty text (after whitespace) is nil.
    pub(crate) fn parse_text(&self, shape_node: Node, text: &[u8]) -> std::result::Result<Option<Node>, gostd::Error> {
        todo!()
    }

    /// putText makes textNode the Text of shapeNode in part through h: it
    /// replaces the shape's Text in place, puts textNode at the end of the
    /// Text slot when the shape has none, and removes the shape's Text
    /// when textNode is nil.
    pub(crate) fn put_text(&self, part: &str, h: &ooxml_edit::Handle, shape_node: Node, text_node: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
