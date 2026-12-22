use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

pub(crate) const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

pub(crate) const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(crate) const EMU_PT: f64 = 12700.0;

/// SlideInfo locates one slide in its deck.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlideInfo {
    /// part name, e.g. "/ppt/slides/slide3.xml"
    pub part: String,
    /// 0-based position in sldIdLst
    pub index: i64,
    /// number of slides in sldIdLst
    pub count: i64,
    /// the slide has show="0"
    pub hidden: bool,
    /// number of hidden slides in the deck
    pub hiddens: i64,
    /// slide size in points (sldSz)
    pub w: f64,
    pub h: f64,
}

/// Locate maps a slide name ("slide3", or a part name such as
/// "/ppt/slides/slide3.xml") to its place in presentation.xml's sldIdLst and
/// reads the slide size from sldSz.
pub fn locate(pkg: &Rc<opc::Package>, slide: &str) -> std::result::Result<SlideInfo, gostd::Error> {
    todo!()
}

/// shortNames returns each part's base name without its .xml suffix.
pub(crate) fn short_names(parts: &[String]) -> Vec<String> {
    todo!()
}

/// emuAttr parses attribute value v as an integer EMU count, reporting success.
pub(crate) fn emu_attr(v: &str, ok: bool) -> Option<f64> {
    todo!()
}
