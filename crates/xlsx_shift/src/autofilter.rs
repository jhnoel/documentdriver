use crate::*;
use gostd::Result;
use gostd::errorf;
use ooxml_xmlscan as xmlscan;
use xlsx_formula::EditKind;

/// ShiftAutoFilter rewrites one worksheet <autoFilter> element for e on
/// its sheet: its ref (ShiftSqref; a filter a delete removes whole is
/// refused, as before), each filterColumn@colId (an offset from the
/// ref's first column: on a column edit it follows its column, and a
/// filterColumn whose column is deleted goes), and its sortState as
/// ShiftSortState does. A filter holding an extension list (x14
/// criteria) is refused when a column edit reaches its columns: the
/// tool does not read inside it.
pub fn shift_auto_filter(src: &str, e: &xlsx_formula::Edit) -> Result<String> {
    shift_filter_xml(src, "autoFilter", e)
}

/// ShiftSortState rewrites one <sortState> element for e on its sheet:
/// sortState@ref and each sortCondition@ref shift as ShiftSqref shifts
/// them; a sortCondition a delete removes whole goes, and so does the
/// sortState when its own ref is removed whole ("" then).
pub fn shift_sort_state(src: &str, e: &xlsx_formula::Edit) -> Result<String> {
    shift_filter_xml(src, "sortState", e)
}

/// filterFrame is one open element of shiftFilterXML: its tag, and
/// whether it goes (its whole span is removed at its end tag).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FilterFrame {
    pub(crate) tag: ooxml_xmlscan::Token,
    pub(crate) remove: bool,
}

/// shiftFilterXML rewrites src, one autoFilter or sortState element
/// (root), for e; see ShiftAutoFilter and ShiftSortState. An element
/// inside one that goes is not rewritten.
pub(crate) fn shift_filter_xml(src: &str, root: &str, e: &xlsx_formula::Edit) -> Result<String> {
    let cols = matches!(e.kind, EditKind::InsertCols | EditKind::DeleteCols);
    let mut patches = Vec::new();
    let mut stack: Vec<FilterFrame> = Vec::new();
    let (mut seen, mut gone) = (false, false);
    let (mut old_c0, mut old_c2, mut new_c0, mut new_c2) = (0, 0, 0, 0);
    let mut removing = 0i64; // open elements at or under one that goes
    let mut pos = 0;
    while pos < src.len() as i64 {
        let t = xmlscan::next(src, pos)?;
        pos = t.end;
        if t.kind == xmlscan::Kind::EndTag {
            let f = match stack.pop() {
                Some(f) if f.tag.name(src) == t.name(src) => f,
                _ => return Err(errorf!("mismatched element tag")),
            };
            if removing > 0 {
                removing -= 1;
                if f.remove {
                    patches.push(xmlscan::Edit {
                        start: f.tag.start,
                        end: t.end,
                        text: String::new(),
                    });
                }
            }
            continue;
        }
        if !t.is_element() {
            continue;
        }
        let name = t.local(src);
        if stack.is_empty() {
            if seen || name != root {
                return Err(errorf!("unexpected element root"));
            }
            seen = true;
        }
        if removing > 0 {
            if t.kind == xmlscan::Kind::StartTag {
                stack.push(FilterFrame {
                    tag: t,
                    remove: false,
                });
                removing += 1;
            }
            continue;
        }
        let mut remove = false;
        let in_filter = stack.len() == 1 && root == "autoFilter";
        if stack.is_empty() && name == "autoFilter" {
            // Without a ref, a defect the input has (ref is required):
            // nothing to shift, and its columns are kept.
            if let Some(a) = xmlscan::find_attr(src, t, "ref") {
                let value = xmlscan::decode_attr(a.raw(src));
                let Some((r, bad)) = xlsx_formula::parse_ref_body(&value) else {
                    return Err(errorf!("invalid autoFilter ref"));
                };
                // #REF!: a defect the input has; it names nothing and
                // is kept, with its columns.
                if !bad {
                    let shifted = shift_sqref(&value, e)?;
                    if shifted.is_empty() {
                        return Err(Refused {
                            construct: "autoFilter reference".into(),
                            ..Refused::default()
                        }
                        .into());
                    }
                    (_, old_c0, _, old_c2) = r.bounds();
                    let Some((n, _)) = xlsx_formula::parse_ref_body(&shifted) else {
                        return Err(errorf!("invalid shifted autoFilter ref"));
                    };
                    (_, new_c0, _, new_c2) = n.bounds();
                    if shifted != value {
                        let text = xmlscan::escape_attr(&shifted, a.quote(src)).into_owned();
                        patches.push(xmlscan::Edit {
                            start: a.value_start,
                            end: a.value_end,
                            text,
                        });
                    }
                }
            }
        } else if in_filter && name == "filterColumn" && cols && old_c0 > 0 {
            let Some(a) = xmlscan::find_attr(src, t, "colId") else {
                return Err(errorf!("filterColumn without colId"));
            };
            let id = match gostd::strconv::atoi(a.raw(src)) {
                Ok(id) if (0..xlsx_formula::MAX_COLS).contains(&id) => id,
                _ => return Err(errorf!("invalid filterColumn colId")),
            };
            let mut col = old_c0 + id;
            if e.kind == EditKind::DeleteCols {
                if col >= e.at + e.count {
                    col -= e.count;
                } else if col >= e.at {
                    remove = true;
                }
            } else if col >= e.at {
                col += e.count;
            }
            if !remove && col - new_c0 != id {
                if col < new_c0 || col > new_c2 {
                    return Err(Refused {
                        construct: "autoFilter column".into(),
                        ..Refused::default()
                    }
                    .into());
                }
                patches.push(xmlscan::Edit {
                    start: a.value_start,
                    end: a.value_end,
                    text: (col - new_c0).to_string(),
                });
            }
        } else if in_filter && name == "extLst" && cols && old_c0 > 0 && e.at <= old_c2 {
            return Err(Refused {
                construct: "autoFilter extension list".into(),
                ..Refused::default()
            }
            .into());
        } else if name == "sortState" || name == "sortCondition" {
            // Without a ref, a defect the input has, kept as it is.
            if let Some(a) = xmlscan::find_attr(src, t, "ref") {
                let value = xmlscan::decode_attr(a.raw(src));
                let shifted = shift_sqref(&value, e)?;
                if shifted.is_empty() {
                    if stack.is_empty() {
                        gone = true;
                    } else {
                        remove = true;
                    }
                } else if shifted != value {
                    let text = xmlscan::escape_attr(&shifted, a.quote(src)).into_owned();
                    patches.push(xmlscan::Edit {
                        start: a.value_start,
                        end: a.value_end,
                        text,
                    });
                }
            }
        }
        if remove {
            if t.kind == xmlscan::Kind::EmptyTag {
                patches.push(xmlscan::Edit {
                    start: t.start,
                    end: t.end,
                    text: String::new(),
                });
                continue;
            }
            removing = 1;
        }
        if t.kind == xmlscan::Kind::StartTag {
            stack.push(FilterFrame { tag: t, remove });
        }
    }
    if !seen || !stack.is_empty() {
        return Err(errorf!("incomplete element XML"));
    }
    if gone {
        return Ok(String::new());
    }
    xmlscan::apply(src, &mut patches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::tests::{edit, is_refused, own};
    use EditKind::*;

    #[test]
    fn filters_follow_their_columns() {
        let (ins_b, ins_a, del_b) = (
            edit(InsertCols, 2, 1),
            edit(InsertCols, 1, 2),
            edit(DeleteCols, 2, 1),
        );
        let (ins_r, del_r) = (edit(InsertRows, 5, 2), edit(DeleteRows, 3, 1));
        let cols = r#"<autoFilter ref="A1:C9"><filterColumn colId="0"><filters><filter val="a"/></filters></filterColumn><filterColumn colId="1"><filters><filter val="b"/></filters></filterColumn><filterColumn colId="2"><customFilters><customFilter operator="greaterThan" val="3"/></customFilters></filterColumn></autoFilter>"#;
        let sorted = r#"<autoFilter ref="A1:C9"><sortState ref="A2:C9"><sortCondition ref="B2:B9"/><sortCondition ref="C2:C9"/></sortState></autoFilter>"#;
        for (name, local, xml, want, e) in [
            (
                "insert inside",
                "autoFilter",
                cols,
                r#"<autoFilter ref="A1:D9"><filterColumn colId="0"><filters><filter val="a"/></filters></filterColumn><filterColumn colId="2"><filters><filter val="b"/></filters></filterColumn><filterColumn colId="3"><customFilters><customFilter operator="greaterThan" val="3"/></customFilters></filterColumn></autoFilter>"#,
                &ins_b,
            ),
            (
                "insert before",
                "autoFilter",
                cols,
                r#"<autoFilter ref="C1:E9"><filterColumn colId="0"><filters><filter val="a"/></filters></filterColumn><filterColumn colId="1"><filters><filter val="b"/></filters></filterColumn><filterColumn colId="2"><customFilters><customFilter operator="greaterThan" val="3"/></customFilters></filterColumn></autoFilter>"#,
                &ins_a,
            ),
            (
                "delete a filtered column",
                "autoFilter",
                cols,
                r#"<autoFilter ref="A1:B9"><filterColumn colId="0"><filters><filter val="a"/></filters></filterColumn><filterColumn colId="1"><customFilters><customFilter operator="greaterThan" val="3"/></customFilters></filterColumn></autoFilter>"#,
                &del_b,
            ),
            (
                "rows keep columns",
                "autoFilter",
                cols,
                r#"<autoFilter ref="A1:C11"><filterColumn colId="0"><filters><filter val="a"/></filters></filterColumn><filterColumn colId="1"><filters><filter val="b"/></filters></filterColumn><filterColumn colId="2"><customFilters><customFilter operator="greaterThan" val="3"/></customFilters></filterColumn></autoFilter>"#,
                &ins_r,
            ),
            (
                "filter sort grows",
                "autoFilter",
                sorted,
                r#"<autoFilter ref="A1:C11"><sortState ref="A2:C11"><sortCondition ref="B2:B11"/><sortCondition ref="C2:C11"/></sortState></autoFilter>"#,
                &ins_r,
            ),
            (
                "filter sort column deleted",
                "autoFilter",
                sorted,
                r#"<autoFilter ref="A1:B9"><sortState ref="A2:B9"><sortCondition ref="B2:B9"/></sortState></autoFilter>"#,
                &del_b,
            ),
            (
                "filter sort row deleted",
                "autoFilter",
                sorted,
                r#"<autoFilter ref="A1:C8"><sortState ref="A2:C8"><sortCondition ref="B2:B8"/><sortCondition ref="C2:C8"/></sortState></autoFilter>"#,
                &del_r,
            ),
            (
                "sheet sort",
                "sortState",
                r#"<sortState ref="A2:C9"><sortCondition ref="B2:B9"/></sortState>"#,
                r#"<sortState ref="A2:D9"><sortCondition ref="C2:C9"/></sortState>"#,
                &ins_b,
            ),
            (
                "sheet sort gone",
                "sortState",
                r#"<sortState ref="B2:B9"><sortCondition ref="B2:B9"/></sortState>"#,
                "",
                &del_b,
            ),
            (
                "stale ref kept",
                "autoFilter",
                r##"<autoFilter ref="#REF!"><filterColumn colId="1"/></autoFilter>"##,
                r##"<autoFilter ref="#REF!"><filterColumn colId="1"/></autoFilter>"##,
                &del_b,
            ),
        ] {
            assert_eq!(element(local, xml, &own(), e).unwrap().0, want, "{name}");
        }
    }

    // An x14 extension list inside the filter is not rewritten: a column
    // edit that reaches the filter's columns is refused.
    #[test]
    fn extension_list_refused() {
        let x = r#"<autoFilter ref="A1:C9"><extLst><ext uri="{x}"/></extLst></autoFilter>"#;
        assert!(is_refused(element(
            "autoFilter",
            x,
            &own(),
            &edit(InsertCols, 2, 1)
        )));
        for e in [edit(InsertRows, 2, 1), edit(InsertCols, 4, 1)] {
            assert!(element("autoFilter", x, &own(), &e).is_ok());
        }
    }
}
