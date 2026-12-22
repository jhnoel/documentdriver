use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// propWriter edits one property container through its handle.
#[derive(Clone)]
pub(crate) struct PropWriter {
    pub(crate) h: Rc<ooxml_edit::Handle>,
    pub(crate) bag: Option<Node>,
}

impl PropWriter {
    /// ensure returns bag's child w:tag under parent, created where the
    /// schema puts it when there is none.
    pub(crate) fn ensure(&self, parent: impl Into<Option<Node>>, tag: &str) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}

/// rowPropertyOrder is the order Word writes the row properties in: the
/// base properties of CT_TrPrBase are a repeated choice, which fixes no
/// order, followed by the row's revision marks and its property change.
pub(crate) static ROW_PROPERTY_ORDER: &'static [&'static str] = &[
    "cnfStyle",
    "divId",
    "gridBefore",
    "gridAfter",
    "wBefore",
    "wAfter",
    "cantSplit",
    "trHeight",
    "tblHeader",
    "tblCellSpacing",
    "jc",
    "hidden",
    "ins",
    "del",
    "trPrChange",
];

impl PropWriter {
    /// ensureRowProperty returns w:trPr's child w:tag, placing a new one
    /// before the first child Word writes after it (the schema's repeated
    /// choice cannot place it, so the position is chosen here).
    pub(crate) fn ensure_row_property(&self, tr_pr: impl Into<Option<Node>>, tag: &str) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// set sets WordprocessingML attribute local on n.
    pub(crate) fn set(&self, n: impl Into<Option<Node>>, local: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// unset removes every attribute of n with local name local, whatever its
    /// prefix.
    pub(crate) fn unset(&self, n: impl Into<Option<Node>>, local: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// val gives child w:tag the value v.
    pub(crate) fn val(&self, tag: &str, v: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// align gives child w:jc (a CT_JcTable) the alignment v (left, center or
    /// right), named as the container's conformance class spells it
    /// (model.Side: start and end in a Strict part); an alignment it has
    /// under its other name (start for left: model.SideOf) is kept.
    pub(crate) fn align(&self, v: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// remove removes every child w:tag of the container.
    pub(crate) fn remove(&self, tag: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// width writes a CT_TblWidth child w:tag of parent: auto, points (dxa
    /// twips) or a percentage (pct). A width that already reads as the one
    /// asked (model.TableWidth: "72pt" is 1440 twips, "50%" is 2500
    /// fiftieths) is kept as it is stored; a changed one is written in the
    /// form w:w already has, or with none in the form of the part's
    /// conformance class (model.FormatTwips, model.FormatPercent); a new
    /// auto width's w:w is zero in that form ("0pt" in a Strict part, whose
    /// ST_MeasurementOrPercent takes no count), and an auto width held
    /// without a w:w is left so. A length past Word's largest that is not the
    /// one held is refused at field (beyondStored).
    pub(crate) fn width(&self, parent: impl Into<Option<Node>>, tag: &str, tw: &TableWidth, field: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// setChanged sets WordprocessingML attribute local on n to value unless
    /// it already holds it.
    pub(crate) fn set_changed(&self, n: impl Into<Option<Node>>, local: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// twipsAttr sets length attribute local of n to v twips: a value that
    /// already reads as v is kept as stored, a changed one is written in its
    /// form or the conformance class's (model.FormatTwips), and one past
    /// Word's largest length that is not the one held is refused at field.
    pub(crate) fn twips_attr(&self, n: impl Into<Option<Node>>, local: &str, v: i64, field: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// padding writes the sides of a margins child w:tag (w:tblCellMar,
    /// w:tcMar), each named as the container's conformance class spells it
    /// (model.Side: w:start and w:end in a Strict part).
    pub(crate) fn padding(&self, tag: &str, p: &CellPadding) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// borders writes the sides of a borders child w:tag (w:tblBorders,
    /// w:tcBorders): style, colour (theme colour attributes go) and width in
    /// eighths of a point, each side named as the container's conformance
    /// class spells it (model.Side: w:start and w:end in a Strict part).
    pub(crate) fn borders(&self, tag: &str, b: &TableBorders) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// onOff writes an on/off row property: Word's bare element for on, "off"
    /// for off, or "0" in a Strict part. The pinned Transitional schema's
    /// ST_OnOff (shared-commonSimpleTypes.xsd) is the union of xsd:boolean
    /// and ST_OnOff1, on and off; "0" is xsd:boolean's, valid in both
    /// classes, and what Word's Strict files write for off (w:autoSpaceDN in
    /// the styles of the corpus's tdf116410.docx).
    pub(crate) fn on_off(&self, tag: &str, on: bool) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// clears removes the children the clear list names, by field.
    pub(crate) fn clears(&self, fields: &[String], tags: &std::collections::BTreeMap<String, String>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// pendingRecord reports whether property container bag (nil: none) has a
/// pending property change of its own.
pub(crate) fn pending_record(bag: impl Into<Option<Node>>, record: &str) -> bool {
    todo!()
}

/// ensureBag returns element e's property container w:tag, creating it
/// where the schema puts it. created reports a new one, which the caller
/// removes again when the edit leaves it empty.
pub(crate) fn ensure_bag(h: &ooxml_edit::Handle, e: impl Into<Option<Node>>, tag: &str) -> std::result::Result<(Node, bool), gostd::Error> {
    todo!()
}

/// dropIfEmpty removes a container the edit created and left empty.
pub(crate) fn drop_if_empty(h: &ooxml_edit::Handle, bag: impl Into<Option<Node>>, created: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}
