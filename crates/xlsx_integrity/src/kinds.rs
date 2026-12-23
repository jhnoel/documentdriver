use crate::*;

/// KindDoc is one finding kind and what it says about a workbook, as
/// `xlsx help hazards` lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KindDoc {
    pub kind: Kind,
    pub doc: String,
}

/// reason is the class of a finding's kind as a `defect` hazard names it
/// (plan's DEFECT_REASONS): xml for markup that does not parse, package for
/// the parts, content types and relationships, schema for markup the
/// format's schema does not allow, integrity for the rest: names, counts,
/// ranges, limits and references that do not agree.
pub fn reason(kind: &str) -> &'static str {
    match kind {
        XML_MALFORMED => "xml",
        WORKBOOK_ROOT
        | WORKBOOK_NO_SHEETS
        | NAME_EMPTY_CONTAINER
        | WORKSHEET_ROOT
        | WORKSHEET_CHILD_ORDER
        | WORKSHEET_CHILD_COUNT
        | WORKSHEET_EMPTY
        | WORKSHEET_CELL_REF
        | WORKSHEET_CELL_TYPE
        | WORKSHEET_TABLE_REL
        | STYLES_MISSING
        | STYLES_EMPTY => "schema",
        _ if kind.starts_with("package.") => "package",
        _ => "integrity",
    }
}

/// Kinds returns every finding kind with what it means, in the order
/// findings.go declares them. `xlsx help hazards` is generated from it;
/// internal/xlsx/cli's TestHelpHazards fails when a kind of findings.go is
/// missing here.
pub fn kinds() -> Vec<KindDoc> {
    const DOCS: &[(&str, &str)] = &[
        (
            PACKAGE_UNREADABLE,
            "the package cannot be opened as a zip of parts",
        ),
        (PACKAGE_NO_WORKBOOK, "the package names no workbook part"),
        (PACKAGE_RELS, "a relationships part cannot be read"),
        (
            PACKAGE_CONTENT_TYPES,
            "the content types stream cannot be read",
        ),
        (PACKAGE_NO_TYPE, "a part has no content type"),
        (
            PACKAGE_TYPE_MISMATCH,
            "a part's content type is not the one its relationship needs",
        ),
        (
            PACKAGE_PART_MISSING,
            "a relationship targets a part the package does not have",
        ),
        (PACKAGE_PART_READ, "a part cannot be read"),
        (
            PACKAGE_CALC_CHAIN,
            "a calculation chain part without its relationship, or a relationship without the part",
        ),
        (
            PACKAGE_STRICT,
            "the workbook is Strict OOXML, which the check does not cover",
        ),
        (XML_MALFORMED, "a part is not well-formed XML"),
        (WORKBOOK_ROOT, "the workbook part's root is not a workbook"),
        (WORKBOOK_NO_SHEETS, "the workbook has no sheet"),
        (WORKBOOK_NO_VISIBLE, "every sheet is hidden"),
        (
            SHEET_NAME_DUPLICATE,
            "two sheets have the same name, ignoring case",
        ),
        (
            SHEET_NAME_INVALID,
            "a sheet name is empty or holds a character Excel refuses",
        ),
        (
            SHEET_NAME_HISTORY,
            "a sheet is named History, which Excel reserves",
        ),
        (
            SHEET_NAME_APOSTROPHE,
            "a sheet name starts or ends with an apostrophe",
        ),
        (SHEET_ID_DUPLICATE, "two sheets have the same sheetId"),
        (SHEET_RID_DUPLICATE, "two sheets name the same relationship"),
        (
            SHEET_RID_UNRESOLVED,
            "a sheet names a relationship the workbook does not have",
        ),
        (
            NAME_DUPLICATE,
            "two defined names have the same name and scope",
        ),
        (
            NAME_REF_SHAPED,
            "a defined name looks like a cell reference",
        ),
        (NAME_INVALID, "a defined name is not a valid name"),
        (
            NAME_LOCAL_SHEET,
            "a defined name is scoped to a sheet the workbook does not have",
        ),
        (NAME_EMPTY_CONTAINER, "definedNames has no defined name"),
        (
            LIMIT_SHEET_NAME,
            "a sheet name is longer than 31 characters",
        ),
        (
            LIMIT_DEFINED_NAME_SIZE,
            "a defined name is longer than 255 characters",
        ),
        (WORKSHEET_ROOT, "a sheet part's root is not a worksheet"),
        (
            WORKSHEET_CHILD_ORDER,
            "a worksheet's elements are out of schema order",
        ),
        (
            WORKSHEET_CHILD_COUNT,
            "a worksheet element occurs more often than the schema allows",
        ),
        (
            WORKSHEET_EMPTY,
            "a worksheet element that needs children has none",
        ),
        (WORKSHEET_ROW_ORDER, "rows are out of order or repeated"),
        (
            WORKSHEET_CELL_ORDER,
            "cells of a row are out of order or repeated",
        ),
        (
            WORKSHEET_CELL_ROW,
            "a cell's reference is in another row than its row element",
        ),
        (WORKSHEET_CELL_REF, "a cell reference is not valid"),
        (
            WORKSHEET_CELL_TYPE,
            "a cell's type is not one the schema allows",
        ),
        (
            WORKSHEET_STYLE,
            "a cell names a style the styles part does not have",
        ),
        (
            WORKSHEET_DXF,
            "a conditional format rule's dxfId names no entry of the styles part's dxfs list",
        ),
        (
            WORKSHEET_SST,
            "a cell names a shared string the workbook does not have",
        ),
        (
            WORKSHEET_SHARED_ORPH,
            "a shared formula group has no master cell",
        ),
        (
            WORKSHEET_SHARED_DUP,
            "a shared formula group has two master cells",
        ),
        (
            WORKSHEET_ARRAY_REF,
            "an array or shared formula's range is not valid or does not hold its cell",
        ),
        (
            WORKSHEET_MERGE_REF,
            "a merged range is not valid or is outside the grid",
        ),
        (WORKSHEET_MERGE_OVER, "two merged ranges overlap"),
        (
            WORKSHEET_COLS,
            "a column entry's range is not valid, or overlaps or follows an earlier one",
        ),
        (
            WORKSHEET_DIMENSION,
            "the sheet's dimension is not a valid range",
        ),
        (WORKSHEET_TABLE_REL, "a table part reference has no r:id"),
        (LIMIT_ROW, "a row number is past 1048576"),
        (LIMIT_COLUMN, "a column is past XFD"),
        (
            LIMIT_CELL_TEXT,
            "a cell's text is longer than 32767 characters",
        ),
        (LIMIT_FORMULA, "a formula is longer than Excel allows"),
        (
            TABLE_HEADER_MISMATCH,
            "a table's header cell does not read as its column's name",
        ),
        (TABLE_HEADER_MISSING, "a table column has no header cell"),
        (TABLE_HEADER_ROWS, "a table's headerRowCount is not 0 or 1"),
        (
            TABLE_REF,
            "a table's range is not valid or is outside the grid",
        ),
        (
            TABLE_COLUMN_COUNT,
            "a table's column count is not its range's width",
        ),
        (
            TABLE_COLUMN_DUP,
            "two columns of a table have the same name, ignoring case",
        ),
        (
            TABLE_NAME_DUPLICATE,
            "two tables have the same name or display name, ignoring case",
        ),
        (TABLE_ID_DUPLICATE, "two tables have the same id"),
        (
            TABLE_FILTER,
            "a table's filter range is not within the table",
        ),
        (
            STYLES_MISSING,
            "the styles part lacks a list cells need (cellXfs)",
        ),
        (
            STYLES_RANGE,
            "a style entry names an entry another list does not have",
        ),
        (
            STYLES_COUNT,
            "a styles list's count is not its number of entries",
        ),
        (STYLES_EMPTY, "a styles list that needs an entry has none"),
        (
            SST_UNIQUE_COUNT,
            "the shared strings' uniqueCount is not their number of items",
        ),
        (
            LIMIT_SST_ITEM_LEN,
            "a shared string is longer than 32767 characters",
        ),
    ];
    DOCS.iter()
        .map(|&(kind, doc)| KindDoc {
            kind: kind.into(),
            doc: doc.into(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind has one of the four reasons of a defect.
    #[test]
    fn every_kind_has_a_reason() {
        let reasons: std::collections::BTreeSet<_> =
            kinds().iter().map(|k| reason(&k.kind)).collect();
        assert_eq!(
            reasons.into_iter().collect::<Vec<_>>(),
            ["integrity", "package", "schema", "xml"]
        );
        for (kind, want) in [
            (PACKAGE_RELS, "package"),
            (XML_MALFORMED, "xml"),
            (WORKSHEET_CHILD_ORDER, "schema"),
            (STYLES_COUNT, "integrity"),
        ] {
            assert_eq!(reason(kind), want, "{kind}");
        }
    }
}
