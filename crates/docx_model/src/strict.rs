use crate::*;
use ooxml_tree::Node;

/// strictSides maps each Transitional name of a leading or trailing side
/// to the name Strict (ISO/IEC 29500-1 Strict) gives it. The pinned
/// Transitional schema (wml.xsd of OfficeOpenXML-XMLSchema-
/// Transitional.zip, see internal/ooxml/schema) declares both names in
/// one type wherever they occur: the attributes of CT_Ind (left and
/// start, right and end, leftChars and startChars, rightChars and
/// endChars), the children of CT_TblBorders, CT_TcBorders, CT_TblCellMar
/// and CT_TcMar (left and start, right and end), and the values of ST_Jc,
/// ST_JcTable and ST_TabJc (the same). The Strict files of the docx
/// corpus (tdf82065_Ind_start_strict.docx, tdf79272_strictDxa.docx,
/// tdf116410.docx, strict.docx), saved by Word, use only the Strict
/// names; Word's Strict files keep w:pgMar's w:left and w:right, which
/// have no other name.
pub(crate) const STRICT_SIDES: [(&str, &str); 4] = [
    ("left", "start"),
    ("right", "end"),
    ("leftChars", "startChars"),
    ("rightChars", "endChars"),
];

/// IsStrict reports whether element e is in the Strict WordprocessingML
/// namespace: the conformance class whose names a write into its part
/// takes.
pub fn is_strict(e: impl Into<Option<Node>>) -> bool {
    e.into().is_some_and(|e| e.space() == NS_STRICT_W)
}

/// Side returns the name the conformance class of element e gives the
/// side, attribute or value name (left, right, leftChars, rightChars,
/// as the Transitional vocabulary spells them): the Strict name in a
/// Strict part (strictSides), name itself otherwise.
pub fn side(e: impl Into<Option<Node>>, name: &str) -> &str {
    side_in(is_strict(e), name)
}

/// SideIn is Side for a part whose class is known: strict for the Strict
/// one.
pub fn side_in(strict: bool, name: &str) -> &str {
    match STRICT_SIDES.iter().find(|(t, _)| *t == name) {
        Some((_, s)) if strict => s,
        _ => name,
    }
}

/// SideOf returns the Transitional name of side, attribute or value name
/// when it is one of the Strict names Side writes (start for left, end
/// for right, startChars and endChars), name itself otherwise: the name
/// a reader resolves whatever class the part is in.
pub fn side_of(name: &str) -> &str {
    STRICT_SIDES
        .iter()
        .find(|(_, s)| *s == name)
        .map_or(name, |(t, _)| t)
}

/// NewTwips is the value to write for a new length of v twips (an
/// attribute that holds none) on element e or in e's part: v in the form
/// of the part's conformance class (FormatTwips with no stored value:
/// in a Strict part a universal measure in points, as Word's Strict
/// files write lengths; else the count of twips).
pub fn new_twips(e: impl Into<Option<Node>>, v: i64) -> String {
    format_twips("", false, is_strict(e), v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides() {
        assert_eq!(side_in(true, "leftChars"), "startChars");
        assert_eq!(side_in(false, "left"), "left");
        assert_eq!(side_in(true, "top"), "top");
        assert_eq!(side_of("end"), "right");
        assert_eq!(side_of("left"), "left");
    }
}
