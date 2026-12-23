use crate::*;
use std::rc::Rc;
use std::sync::LazyLock;

/// Vocab is the namespace families the docx side writes: WordprocessingML
/// (tabulated), relationships, the w14 extension, and Office Math (whose
/// equations the WordprocessingML tables place).
pub fn vocab() -> &'static ooxml_edit::Vocab {
    static V: LazyLock<ooxml_edit::Vocab> =
        LazyLock::new(|| ooxml_edit::Vocab(vec![*wml(), ooxml_edit::REL, *w14(), *m()]));
    &V
}

/// Format is what the edit core needs from WordprocessingML: its
/// namespaces, the units the verifier compares, the complex type of an
/// element (where Ensure and the placed inserts start their walk) and the
/// units a path must not step into (another unit: a handle on a paragraph
/// cannot reach into a table nested in a text box, or a section).
pub fn format() -> ooxml_edit::Format {
    ooxml_edit::Format {
        vocab: vocab().clone(),
        units: units(),
        type_: Some(Rc::new(|e| type_(e).map(Into::into))),
        bound: Some(Rc::new(is_unit)),
        // Run properties: EG_RPrBase is a repeated choice in both the
        // transitional and the strict schema (ECMA-376 5th edition), so
        // neither fixes their order; new ones go in declaration order.
        property_choices: [
            "w:CT_RPr",
            "w:CT_ParaRPr",
            "w:CT_RPrOriginal",
            "w:CT_ParaRPrOriginal",
        ]
        .into_iter()
        .map(|t| (t.into(), true))
        .collect(),
    }
}
