use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use pptx_derive::{PML, is};
use std::rc::Rc;

/// Open opens the deck file at path: its package and its presentation
/// (OpenDeck). A failure is opc's: an *opc.OpenError, an
/// *opc.LimitError, an *opc.PartError or an *opc.MainPartError, each an
/// Explainer worded once for the four tools (rule R7); the caller
/// closes the package.
pub fn open(path: &str) -> gostd::Result<(Rc<opc::Package>, Rc<Deck>)> {
    let p = opc::open(path)?;
    match open_deck(&p) {
        Ok(d) => Ok((p, d)),
        Err(err) => {
            // The open failed: closing releases the file, and its error adds nothing.
            let _ = p.close();
            Err(err)
        }
    }
}

/// presentation locates the package's presentation part (the target of
/// its one internal officeDocument relationship) and parses it. A
/// package without one or with several (ruling C-batch3-8), whose
/// relationship names no part, or whose part
/// cannot be read or has another root than p:presentation is an
/// *opc.MainPartError; package relationships that cannot be read are
/// opc's *opc.PartError.
pub(crate) fn presentation(p: &Rc<opc::Package>) -> gostd::Result<(String, Document)> {
    let name = p.main_part("presentation", &[ooxml_ctypes::REL_OFFICE_DOCUMENT])?;
    let doc = p.main_tree(&name, "presentation", "presentation", &mut |n: Node| {
        is(n, PML, "presentation")
    })?;
    Ok((name, doc))
}
