use std::sync::LazyLock;

/// Child order of the DrawingML types the builder writes into, slot by
/// slot in schema order; names in one slot form a choice. They are read
/// from the edit layer's generated schema table (edit.ChildOrder), the one
/// table Handle.Ensure places children by.
pub(crate) fn p_pr_slots() -> &'static [Vec<String>] {
    static SLOTS: LazyLock<Vec<Vec<String>>> =
        LazyLock::new(|| drawing_ml_order("a:CT_TextParagraphProperties"));
    &SLOTS
}

/// The child order of a:rPr, as p_pr_slots is that of a:pPr.
pub(crate) fn r_pr_slots() -> &'static [Vec<String>] {
    static SLOTS: LazyLock<Vec<Vec<String>>> =
        LazyLock::new(|| drawing_ml_order("a:CT_TextCharacterProperties"));
    &SLOTS
}

/// drawingMLOrder returns the child order of a DrawingML complex type as
/// local names. The types are fixed and tabulated, so a missing table or
/// a child from another schema is a programming error, reported when the
/// table is first used.
pub(crate) fn drawing_ml_order(typ: &str) -> Vec<Vec<String>> {
    let Some(slots) = pptx_ops_edit::child_order(typ) else {
        panic!("text: {typ} is not in the edit schema table");
    };
    let local = |n: &String| match n.strip_prefix("a:") {
        Some(l) => l.to_string(),
        None => panic!("text: {typ} child {n} is not DrawingML"),
    };
    slots
        .iter()
        .map(|s| s.iter().map(local).collect())
        .collect()
}

/// Attribute order of a:pPr and a:rPr in the schema (ECMA-376
/// dml-main.xsd, CT_TextParagraphProperties and
/// CT_TextCharacterProperties), used to place an attribute the element
/// does not yet have. The edit layer's table holds children only.
pub(crate) static P_PR_ATTRS: &[&str] = &[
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

pub(crate) static R_PR_ATTRS: &[&str] = &[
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
    slots
        .iter()
        .position(|s| s.iter().any(|n| n == local))
        .map_or(-1, |k| k as i64)
}
