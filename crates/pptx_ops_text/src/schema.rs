use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Child order of the DrawingML types the builder writes into, slot by
/// slot in schema order; names in one slot form a choice. They are read
/// from the edit layer's generated schema table (edit.ChildOrder), the one
/// table Handle.Ensure places children by.
// PORT: the Go variable pPrSlots (schema.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn p_pr_slots() -> Vec<Vec<String>> {
    todo!()
}

// PORT: the Go variable rPrSlots (schema.go:16); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn r_pr_slots() -> Vec<Vec<String>> {
    todo!()
}

/// drawingMLOrder returns the child order of a DrawingML complex type as
/// local names. The types are fixed and tabulated, so a missing table or
/// a child from another schema is a programming error, reported when the
/// package loads.
pub(crate) fn drawing_ml_order(typ: &str) -> Vec<Vec<String>> {
    todo!()
}

/// Attribute order of a:pPr and a:rPr in the schema (ECMA-376
/// dml-main.xsd, CT_TextParagraphProperties and
/// CT_TextCharacterProperties), used to place an attribute the element
/// does not yet have. The edit layer's table holds children only.
pub(crate) static P_PR_ATTRS: &'static [&'static str] = &[
    "marL",
    "marR",
    "lvl",
    "indent",
    "algn",
    "defTabSz",
    "rtl",
    "eaLnBrk",
    "fontAlgn",
    "latinLnBrk",
    "hangingPunct",
];

pub(crate) static R_PR_ATTRS: &'static [&'static str] = &[
    "kumimoji",
    "lang",
    "altLang",
    "sz",
    "b",
    "i",
    "u",
    "strike",
    "kern",
    "cap",
    "spc",
    "normalizeH",
    "baseline",
    "noProof",
    "dirty",
    "err",
    "smtClean",
    "smtId",
    "bmk",
];

/// slotIndex returns the slot of local name in slots, -1 if absent.
pub(crate) fn slot_index(slots: &[Vec<String>], local: &str) -> i64 {
    todo!()
}
