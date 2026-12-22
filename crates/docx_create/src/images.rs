use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// media allocates the pictures of one created document: one media part
/// per distinct image (word/media/imageN.<ext>), one relationship per part
/// that shows it, and drawing ids counted from 1 across the document.
#[derive(Clone)]
pub(crate) struct Media {
    pub(crate) ws: Rc<docx_edit::Workspace>,
    /// parts are the media parts by the SHA-256 of their bytes, with the
    /// image's size.
    pub(crate) parts: std::collections::BTreeMap<[u8; 32], MediaPart>,
    /// rels are the relationship ids by source part and media part.
    pub(crate) rels: std::collections::BTreeMap<[String; 2], String>,
    /// next is the last drawing id given, last the last media part
    /// number taken.
    pub(crate) next: i64,
    pub(crate) last: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct MediaPart {
    pub(crate) name: String,
    pub(crate) width: i64,
    pub(crate) height: i64,
}

/// newMedia returns an empty media collector bound to the workspace.
pub(crate) fn new_media(ws: &Rc<docx_edit::Workspace>) -> Media {
    todo!()
}

impl Media {
    /// in is build.Options.Image for pictures in source, a part of the
    /// package.
    pub(crate) fn in_(&mut self, source: &str) -> Rc<dyn Fn(&str) -> std::result::Result<docx_build::Picture, gostd::Error>> {
        todo!()
    }

    /// partName is the next free word/media/imageN.ext, counting on from the
    /// last one taken, so naming a part costs the same however many came
    /// before (ws.PartName counts from 1).
    pub(crate) fn part_name(&mut self, ext: &str) -> String {
        todo!()
    }
}
