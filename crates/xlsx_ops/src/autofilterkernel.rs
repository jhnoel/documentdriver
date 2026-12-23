use crate::*;
use ooxml_xmlscan::{AttrEdit, Edit, Kind};
use xlsx_formula::column_name;
use xlsx_sheet::{ShownColumn, ShownCustom};

/// sheetAutoFilter returns the sheet's autoFilter element as the overlay
/// leaves it, and read (sheet.ReadAutoFilter); None when there is none. An
/// element that cannot be read (two of them, a missing ref, markup that
/// does not lex) is unreadable_target at at.
pub(crate) fn sheet_auto_filter(
    s: &xlsx_edit::Sheet,
) -> std::result::Result<Option<(String, xlsx_sheet::AutoFilter)>, gostd::Error> {
    let Some(xml) = s
        .element("autoFilter")
        .map_err(|err| from_edit(err, "at"))?
    else {
        return Ok(None);
    };
    let f = xlsx_sheet::read_auto_filter(&xml).map_err(|err| {
        let msg = format!(
            "{} cannot be edited safely",
            xlsx_model::sheet_id(&s.name())
        );
        Rejection {
            detail: format!("its autoFilter cannot be read: {err}"),
            ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
        }
    })?;
    Ok(Some((xml, f)))
}

/// filterAt is the address of f's range on sheetName, or the sheet's
/// address when the range does not parse.
pub(crate) fn filter_at(sheet_name: &str, f: &xlsx_sheet::AutoFilter) -> String {
    if !f.ref_ok {
        return xlsx_model::sheet_id(sheet_name);
    }
    xlsx_model::area(sheet_name, f.box_.r1, f.box_.c1, f.box_.r2, f.box_.c2)
}

/// filterCriteriaRefusal is the operation_failed (path at, detail
/// "auto_filter Budget!A1:C10") for a filter with criteria that would be
/// moved or removed (verb): the rows they hide stay hidden and cannot
/// be told from rows hidden by hand.
pub(crate) fn filter_criteria_refusal(
    sheet_name: &str,
    f: &xlsx_sheet::AutoFilter,
    verb: &str,
) -> Rejection {
    let at = filter_at(sheet_name, f);
    let msg = format!(
        "the sheet's filter at {at} has criteria, which hide rows; a filter with criteria is not {verb} (clear its criteria in Excel first)"
    );
    Rejection {
        detail: format!("auto_filter {at}"),
        ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
    }
}

/// planFilterColumns converts a plan's columns to the form
/// sheet.ShowAutoFilter gives (a letter that is not a column is column
/// 0; the rules refuse it first).
pub(crate) fn plan_filter_columns(cols: &[FilterColumn]) -> Vec<xlsx_sheet::ShownColumn> {
    cols.iter()
        .map(|c| ShownColumn {
            col: xlsx_formula::column_index(&c.column).unwrap_or(0),
            values: c.values.clone().unwrap_or_default(),
            blank: deref_bool(c.blank),
            and: deref_bool(c.and),
            custom: c
                .custom
                .iter()
                .flatten()
                .map(|cf| ShownCustom {
                    operator: cf.operator.to_string(),
                    value: cf.value.clone(),
                })
                .collect(),
        })
        .collect()
}

/// SameFilterColumns reports whether a and b are the same columns with
/// the same criteria, in the same order (a nil and an empty list of
/// values or conditions are the same).
pub fn same_filter_columns(a: &[xlsx_sheet::ShownColumn], b: &[xlsx_sheet::ShownColumn]) -> bool {
    a == b
}

/// FilterDatabaseText is the stored formula of the _xlnm._FilterDatabase
/// name for a filter at box on sheetName, as Excel writes it: absolute,
/// sheet-qualified, an area even for one cell (Budget!$A$1:$C$10).
pub fn filter_database_text(sheet_name: &str, box_: xlsx_sheet::SheetBox) -> String {
    let abs = |r: i64, c: i64| format!("${}${r}", column_name(c));
    format!(
        "{}{}:{}",
        xlsx_formula::sheet_prefix(sheet_name, ""),
        abs(box_.r1, box_.c1),
        abs(box_.r2, box_.c2)
    )
}

/// MovedAutoFilter returns the autoFilter element for a filter at box:
/// with no current filter (present false) a new <autoFilter ref/> in the
/// sheet's prefix; otherwise the current element's start tag with its
/// ref replaced and its other attributes kept (an xr:uid), and no
/// children: button settings and the sort state are of the old range.
/// cur is the current filter read from xml.
pub fn moved_auto_filter(
    xml: &str,
    present: bool,
    cur: &xlsx_sheet::AutoFilter,
    prefix: &str,
    box_: xlsx_sheet::SheetBox,
) -> std::result::Result<String, gostd::Error> {
    let value = xlsx_sheet::sqref_text(&[box_]);
    if !present {
        let mut w = ooxml_splice::Writer::default();
        w.start(&format!("{prefix}autoFilter"));
        w.attr("ref", &value);
        w.end();
        return w.string();
    }
    let root = cur.root;
    let tag = ooxml_xmlscan::edit_tag(
        xml,
        root,
        &[AttrEdit {
            name: "ref".into(),
            value,
            remove: false,
        }],
    )?;
    let mut edits = vec![Edit {
        start: root.start,
        end: root.end,
        text: tag,
    }];
    if root.kind == Kind::StartTag {
        let (content_end, _) = ooxml_xmlscan::element_end(xml, root)?;
        edits.push(Edit {
            start: root.end,
            end: content_end,
            text: String::new(),
        });
    }
    ooxml_xmlscan::apply(xml, &mut edits)
}
