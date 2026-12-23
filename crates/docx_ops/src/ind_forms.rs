use crate::*;
use ooxml_tree::Node;
use std::sync::LazyLock;

/// otherIndentForms names, for each w:ind attribute an operation writes,
/// the attributes that state the same indent another way: the other side
/// of a first-line or hanging offset, the margin's other name (w:start
/// beside w:left, w:end beside w:right: a Strict part writes the first,
/// a Transitional one the second, model.Side) and, for a length, the
/// character-unit forms, which Word lets override the twips ones.
/// Writing one form removes the others, so a paragraph never says two
/// things about one indent. A character unit (data-indent-chars) removes
/// only its other character-unit names: the twips beside it are the
/// length Word falls back on, and stay.
pub(crate) static OTHER_INDENT_FORMS: LazyLock<
    std::collections::BTreeMap<&'static str, &'static [&'static str]>,
> = LazyLock::new(|| {
    std::collections::BTreeMap::from([
        ("end", &["right", "rightChars", "endChars"][..]),
        ("endChars", &["rightChars"][..]),
        (
            "firstLine",
            &["hanging", "firstLineChars", "hangingChars"][..],
        ),
        ("firstLineChars", &["hangingChars"][..]),
        (
            "hanging",
            &["firstLine", "firstLineChars", "hangingChars"][..],
        ),
        ("hangingChars", &["firstLineChars"][..]),
        ("left", &["start", "leftChars", "startChars"][..]),
        ("leftChars", &["startChars"][..]),
        ("right", &["end", "rightChars", "endChars"][..]),
        ("rightChars", &["endChars"][..]),
        ("start", &["left", "leftChars", "startChars"][..]),
        ("startChars", &["leftChars"][..]),
    ])
});

/// removeOtherIndentForms removes from w:ind element ind each attribute
/// that states the indent local (an attribute just written) another way
/// (otherIndentForms).
pub(crate) fn remove_other_indent_forms(
    h: &ooxml_edit::Handle,
    ind: Node,
    local: &str,
) -> std::result::Result<(), gostd::Error> {
    for other in OTHER_INDENT_FORMS.get(local).copied().unwrap_or_default() {
        let named = |name: &str| {
            name == *other || name.strip_suffix(other).is_some_and(|p| p.ends_with(':'))
        };
        if let Some(a) = ind.attrs().into_iter().find(|a| named(a.name)) {
            h.remove_node_attr(ind, a.name)?;
        }
    }
    Ok(())
}

/// overridingChars names, for each twips attribute of w:ind an operation
/// writes, the character-unit attributes that override it when nonzero
/// (ECMA-376 Part 1 §17.3.1.12), in the names read resolves them under
/// (view.Styles.InheritedIndentChars: the Transitional ones).
pub(crate) static OVERRIDING_CHARS: LazyLock<
    std::collections::BTreeMap<&'static str, &'static [&'static str]>,
> = LazyLock::new(|| {
    std::collections::BTreeMap::from([
        ("end", &["rightChars"][..]),
        ("firstLine", &["firstLineChars", "hangingChars"][..]),
        ("hanging", &["firstLineChars", "hangingChars"][..]),
        ("left", &["leftChars"][..]),
        ("right", &["rightChars"][..]),
        ("start", &["leftChars"][..]),
    ])
});

/// writtenIndentForm finishes the write of twips attribute local (just
/// set on w:ind element ind): it removes the attributes that state the
/// same indent another way (otherIndentForms), then sets to zero each
/// character-unit attribute overriding local that the paragraph
/// inherits nonzero (inherited, from view.InheritedIndentChars), as
/// Word does, so the twips written take effect; the zero is named as the
/// part's conformance class spells it (model.Side: w:startChars in a
/// Strict part).
pub(crate) fn written_indent_form(
    h: &ooxml_edit::Handle,
    ind: Node,
    local: &str,
    inherited: &[String],
) -> std::result::Result<(), gostd::Error> {
    remove_other_indent_forms(h, ind, local)?;
    for c in OVERRIDING_CHARS.get(local).copied().unwrap_or_default() {
        if inherited.iter().any(|i| i == c) {
            h.set_node_attr(ind, &qname(ind, docx_model::side(ind, c)), "0")?;
        }
    }
    Ok(())
}
