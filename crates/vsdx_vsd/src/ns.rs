use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// The Visio main namespace has two spellings: NSMain2012 is what Visio
/// writes; NSCore2011 is the MS-VSDX schema's targetNamespace. A part in
/// either is read the same way (fixture V11); new content is written in
/// the namespace the part already uses (contract section 10).
pub const NS_MAIN2012: &str = "http://schemas.microsoft.com/office/visio/2012/main";

pub const NS_CORE2011: &str = "http://schemas.microsoft.com/office/visio/2011/1/core";

/// NSRel is the officeDocument relationships namespace of r:id.
pub const NS_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// IsMain reports whether uri is a Visio main namespace (either
/// spelling). Chunk V1.
pub fn is_main(uri: &str) -> bool {
    todo!()
}

/// Theme part namespaces (MS-VSDX 2.3.3.11 Theme XML part): NSDrawingML
/// is DrawingML's main namespace (the a:theme root, ISO/IEC 29500-1
/// 20.1.6.9) and NSTheme the Visio theme extensions (vt:, MS-VSDX
/// 2.3.4.2).
pub const NS_DRAWING_ML: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

pub const NS_THEME: &str = "http://schemas.microsoft.com/office/visio/2012/theme";
