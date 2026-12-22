use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl ObjectSetSpec {
    /// Run applies object.set: it calls setTransform (which scales a
    /// resized group's children and moves the connector ends glued to the
    /// shape), setStyle, setTextBlock, setPicture,
    /// setEnds, setHyperlinks and setLayerMembers
    /// for the fields the spec gives, in that order, and merges their
    /// changed and stale reports into one. Changed holds each changed
    /// address once, in the order the fields first changed it, and stale
    /// joins the non-empty stale details with "; ". The first field that
    /// refuses stops the run with its error, so a refused field's own
    /// refusal is the one reported; the transaction rolls back any field
    /// already written. A spec whose fields all already show their wanted
    /// values changes nothing.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}
