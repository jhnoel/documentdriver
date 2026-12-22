use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SlideDuplicate is slide.duplicate: copy the slide to a new slide part
/// (slideN, N one more than any slide part name in use or deleted by the
/// plan) placed right after it in the slide list and its section, or,
/// with To, immediately before or after To and in To's section. The copy
/// shares what other parts also use (the layout, the notes master, the
/// comment authors, other slides) and the media (pictures, audio, video),
/// as object.duplicate shares pictures; every other part only the slide
/// holds (its notes slide, comments, tags, charts with their workbooks,
/// embedded objects, diagrams, controls) is copied under a new name, so
/// that no two slides share it. Relationship ids and object ids are kept;
/// every a16:creationId and p14:creationId gets a new value from the
/// transaction's ids.Source. A relationship of the copied notes slide (or
/// any copied part but the slide) to the source slide that no attribute
/// uses (the notes slide's own back-reference) points at the copy; links
/// and actions that jump to a slide, the source included, keep their
/// target. Copied comments are renumbered after their author's lastIdx,
/// which is raised. Custom shows do not list the copy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideDuplicate {
    pub slide: String,
    /// To is the slide to place the copy beside ("" for right after
    /// Slide); Position is "before" or "after" it.
    pub to: String,
    pub position: String,
    /// Alias is the slide alias the copy is bound to ("" for none).
    pub alias: String,
}

impl Op for SlideDuplicate {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl SlideDuplicate {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }
}

/// maxSlideID bounds p:sldId@id: ST_SlideId is 256 to 2147483647.
pub(crate) const MAX_SLIDE_ID: i64 = 2147483647;

/// sharedRels are the relationship types whose targets a copy shares
/// even when only the slide holds them: media (as object.duplicate shares
/// pictures), slides a link jumps to, and custom XML data.
pub(crate) static SHARED_RELS: &'static [&'static str] = &[
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
    "http://schemas.microsoft.com/office/2007/relationships/media",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video",
    "http://schemas.microsoft.com/office/2007/relationships/hdphoto",
    "http://schemas.microsoft.com/office/2017/06/relationships/model3d",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml",
];

impl SlideDuplicate {
    /// apply copies the slide and places the copy.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// beside is the position immediately before or after e.
pub(crate) fn beside(e: Node, position: &str) -> ooxml_edit::Position {
    todo!()
}

/// relAttrName returns the qualified name of the r:id attribute of a
/// slide list entry, in the prefix the presentation part uses.
pub(crate) fn rel_attr_name(e: Node) -> String {
    todo!()
}

/// relAttr returns the relationship id a slide list entry names.
pub(crate) fn rel_attr(e: Node) -> String {
    todo!()
}

/// nextSlideID returns one more than the largest p:sldId@id of the slide
/// list (256 for an empty list), refusing at field when that is past
/// ST_SlideId.
pub(crate) fn next_slide_id(root: impl Into<Option<Node>>, field: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

impl Tx {
    /// copySet returns the parts the copy gets its own copy of, the slide
    /// first: the parts reached from the slide through internal
    /// relationships, among owned (the parts only the slide holds, heldBy),
    /// not through a relationship of a shared type (sharedRels), in the
    /// order first reached. A slide with modern comments is refused: their
    /// thread and slide markers are not renumbered.
    pub(crate) fn copy_set(&self, slide: &str, owned: &[String]) -> std::result::Result<Vec<String>, gostd::Error> {
        todo!()
    }

    /// legacyComments reports whether part is a PresentationML comments
    /// part (p:cmLst), by its content type.
    pub(crate) fn legacy_comments(&self, part: &str) -> bool {
        todo!()
    }

    /// newNames returns a new part name for each part to copy, by PartKey:
    /// the same folder and stem with the next free number (slide3.xml
    /// becomes slideN.xml, Microsoft_Excel_Worksheet.xlsx
    /// Microsoft_Excel_Worksheet1.xlsx), N one more than the largest in use
    /// by a part, by a relationship target (a dangling one must not come to
    /// point at a new part) or by a part the plan deleted.
    pub(crate) fn new_names(&self, parts: &[String]) -> std::result::Result<std::collections::BTreeMap<String, String>, gostd::Error> {
        todo!()
    }
}

/// splitNumbered splits a part name into its folder (with the slash),
/// the stem of its file name before any trailing digits, and its
/// extension (with the dot).
pub(crate) fn split_numbered(name: &str) -> (String, String, String) {
    todo!()
}

/// numbered returns the case-blind key of a part name's folder, stem and
/// extension, and the number its file name carries before the extension
/// (0 for none, or one too large to read).
pub(crate) fn numbered(name: &str) -> (String, i64) {
    todo!()
}

/// slideCopy is one slide.duplicate's copying state: the new names, the
/// new creation ids by original value, and the comment renumbering.
///
/// (Go: `slideCopy`)
#[derive(Clone)]
pub(crate) struct SlideCopyInner {
    pub(crate) t: Rc<Tx>,
    pub(crate) slide: String,
    /// new part name by PartKey of the original
    pub(crate) names: std::collections::BTreeMap<String, String>,
    /// guids and creation are the new a16:creationId and p14:creationId
    /// values by original value, one per distinct original.
    pub(crate) guids: std::collections::BTreeMap<String, String>,
    pub(crate) creation: std::collections::BTreeMap<String, String>,
    /// cmAuthors is the comment authors region, its p:cmAuthor elements
    /// by id and the last index each uses, when comments are copied.
    pub(crate) cm_authors: Option<Rc<ooxml_edit::Handle>>,
    pub(crate) author_el: std::collections::BTreeMap<String, Node>,
    pub(crate) last_idx: std::collections::BTreeMap<String, i64>,
    pub(crate) raised: std::collections::BTreeMap<String, bool>,
}

impl SlideCopyInner {
    /// authors opens the comment authors part when the copy includes
    /// comments, reading each author's lastIdx. It refuses when the
    /// presentation has none, or an author has no readable lastIdx.
    pub(crate) fn authors(&mut self, copies: &[String], prels: &opc::Rels) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// raiseLastIdx writes the lastIdx of every author whose comments were
    /// copied.
    pub(crate) fn raise_last_idx(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// copyPart adds the copy of part src under its new name, its XML with
    /// new creation ids (and, for comments, new indexes), and the copy of
    /// its relationships with targets moved to the copies.
    pub(crate) fn copy_part(&mut self, src: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// copyRels adds the relationships part of the copy name of src: src's
    /// relationships with their ids, each internal one to a copied part
    /// retargeted to the copy, and one to the source slide from a part other
    /// than the slide that no attribute uses (used) to the copied slide.
    pub(crate) fn copy_rels(&self, src: &str, name: &str, used: &std::collections::BTreeMap<String, bool>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// rewrite returns the XML of a copied part with every a16:creationId
    /// and p14:creationId given a new value and, in a comments part, every
    /// comment renumbered after its author's lastIdx (replies' p15:parentCm
    /// following), recording in used every attribute value the part holds.
    pub(crate) fn rewrite(&mut self, src: &str, data: &str, used: &std::collections::BTreeMap<String, bool>) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// renumber assigns each comment of a comments part, by author in
    /// document order, the next index after its author's lastIdx, raising
    /// it. It refuses a comment whose author the comment authors do not
    /// list.
    pub(crate) fn renumber(&mut self, src: &str, data: &str) -> std::result::Result<std::collections::BTreeMap<String, Vec<i64>>, gostd::Error> {
        todo!()
    }
}

/// creationValue turns a GUID into a p14:creationId value: an unsigned
/// 32-bit number from its first eight hex digits, never 0.
pub(crate) fn creation_value(guid: &str) -> String {
    todo!()
}

/// attrValue is an attribute value to write on an element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct AttrValue {
    pub(crate) name: String,
    pub(crate) value: String,
}

/// attrRewriter is the tree.Visitor of rewriteAttrs.
#[derive(Clone)]
pub(crate) struct AttrRewriter {
    pub(crate) src: String,
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) used: std::collections::BTreeMap<String, bool>,
    pub(crate) pick: Rc<dyn Fn(&str, Node) -> Vec<AttrValue>>,
    pub(crate) edits: Vec<ooxml_xmlscan::Edit>,
}

impl ooxml_tree::Visitor for AttrRewriter {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl AttrRewriter {
    /// Start records the element's namespaces and attribute values, and the
    /// edits pick asks for on its existing attributes.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End drops the element's namespaces.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf ignores text and other leaves.
    pub fn leaf(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// rewriteAttrs scans the XML src and returns it with the values of the
/// attributes pick names, per element (given the element's namespace),
/// replaced; bytes outside them are copied. When used is not nil it
/// receives every attribute value of the document.
pub(crate) fn rewrite_attrs(src: &str, used: &std::collections::BTreeMap<String, bool>, pick: Rc<dyn Fn(&str, Node) -> Vec<AttrValue>>) -> std::result::Result<String, gostd::Error> {
    todo!()
}

impl Tx {
    /// CreatedSlides returns the addresses of the slides slide.duplicate made
    /// so far, in the order made.
    pub fn created_slides(&self) -> Vec<String> {
        todo!()
    }
}
