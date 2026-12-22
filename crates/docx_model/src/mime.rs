use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ImageMIME returns the media type read labels an image part with in its
/// asset manifest, by the part name's extension
/// (after the last ".", ASCII case-insensitive), and false for a part it
/// does not list as an asset.
///
/// These labels are read's output vocabulary, taken over from docxdriver
/// 0.5.2, not content types read from or written to a package; bmp and webp have no Office-authored source in the ctypes table,
/// so this file is exempt from TestContentTypesFromTable.
pub fn image_mime(part: &str) -> Option<String> {
    todo!()
}

/// ImageExt is the lowercased text after the last "." of a part name (the
/// whole name when it has none), as docxdriver takes an asset's extension.
pub fn image_ext(part: &str) -> String {
    todo!()
}
