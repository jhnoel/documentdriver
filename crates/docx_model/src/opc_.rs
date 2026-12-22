use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Package {
    /// OPC returns the opc package under the read model, for the shared
    /// engine's readers (the core properties).
    pub fn opc(&self) -> Rc<opc::Package> {
        todo!()
    }
}
