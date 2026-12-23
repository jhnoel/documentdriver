use crate::*;
use std::rc::Rc;

impl Package {
    /// OPC returns the opc package under the read model, for the shared
    /// engine's readers (the core properties).
    pub fn opc(&self) -> &Rc<opc::Package> {
        &self.opc
    }
}
