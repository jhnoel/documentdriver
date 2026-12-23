use crate::*;
use ooxml_xmlscan::{AttrEdit, Kind};

/// AddMerge returns mergeCells (Sheet.Element's bytes, "" for none) with
/// <mergeCell ref="area"/> appended and count updated (made when ""). An
/// area overlapping an existing merge is a Rejection (operation_failed,
/// detail the merge it overlaps).
pub fn add_merge(
    merge_cells: &str,
    prefix: &str,
    area: &str,
) -> std::result::Result<String, gostd::Error> {
    let r = merge_area(area)?;
    let child = format!("<{prefix}mergeCell ref=\"{area}\"/>");
    if merge_cells.is_empty() {
        return Ok(format!(
            "<{prefix}mergeCells count=\"1\">{child}</{prefix}mergeCells>"
        ));
    }
    let list = xlsx_sheet::merges(merge_cells).map_err(unreadable_merges)?;
    let (a, b, c, d) = r.bounds();
    for cell in &list.cells {
        let (x, y, z, w) = cell.area.bounds();
        if a <= z && x <= c && b <= w && y <= d {
            let r = refuse(
                cli::CODE_OPERATION_FAILED,
                "at",
                "merge overlaps an existing merge",
            );
            return Err(Rejection {
                detail: cell.ref_.clone(),
                ..r
            }
            .into());
        }
    }
    let s = if list.root.kind == Kind::EmptyTag {
        let name = list.root.name(merge_cells);
        let end = list.root.end as usize;
        format!(
            "{}>{child}</{name}>{}",
            &merge_cells[..end - 2],
            &merge_cells[end..]
        )
    } else {
        let (head, tail) = merge_cells.split_at(list.content_end as usize);
        format!("{head}{child}{tail}")
    };
    set_merge_count(&s, list.cells.len() as i64 + 1)
}

/// RemoveMerge returns mergeCells without the mergeCell whose ref is area
/// (compared normalised), count updated; "" when it empties (R7). A
/// missing merge is a Rejection (not_found).
pub fn remove_merge(merge_cells: &str, area: &str) -> std::result::Result<String, gostd::Error> {
    let r = merge_area(area)?;
    let not_found = || Err(refuse(cli::CODE_NOT_FOUND, "at", "merge not found").into());
    if merge_cells.is_empty() {
        return not_found();
    }
    let list = xlsx_sheet::merges(merge_cells).map_err(unreadable_merges)?;
    let Some(cell) = list.cells.iter().find(|c| c.area.bounds() == r.bounds()) else {
        return not_found();
    };
    if list.cells.len() == 1 {
        return Ok(String::new());
    }
    let s = format!(
        "{}{}",
        &merge_cells[..cell.start as usize],
        &merge_cells[cell.end as usize..]
    );
    set_merge_count(&s, list.cells.len() as i64 - 1)
}

/// mergeArea parses s as an A1 cell or area (formula.ParseArea); s that
/// is not one is the merge kernel's "invalid merge range" error.
pub(crate) fn merge_area(s: &str) -> std::result::Result<xlsx_formula::Range, gostd::Error> {
    xlsx_formula::parse_area(s)
        .ok_or_else(|| gostd::errorf!("invalid merge range {}", gostd::fmt::q(s)))
}

/// setMergeCount returns s with its mergeCells count attribute set to n
/// (xmlscan.EditTag on the root tag: an existing count keeps its quote
/// and spacing, a missing one is inserted right after the last
/// attribute, or after the tag name).
pub(crate) fn set_merge_count(s: &str, n: i64) -> std::result::Result<String, gostd::Error> {
    let root = ooxml_xmlscan::next(s, 0)?;
    let count = AttrEdit {
        name: "count".into(),
        value: gostd::strconv::itoa(n),
        remove: false,
    };
    let tag = ooxml_xmlscan::edit_tag(s, root, &[count])?;
    Ok(format!(
        "{}{tag}{}",
        &s[..root.start as usize],
        &s[root.end as usize..]
    ))
}

/// unreadable_merges is the refusal of an edit to a mergeCells that
/// xlsx_sheet::merges cannot read.
fn unreadable_merges(err: gostd::Error) -> gostd::Error {
    let msg = "the sheet's merged ranges cannot be edited safely";
    Rejection {
        detail: err.to_string(),
        ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rejection(e: gostd::Error) -> Rejection {
        e.downcast_ref::<Rejection>().unwrap().clone()
    }

    #[test]
    fn adds_and_removes() {
        let src = r#"<x:mergeCells count='9'><x:mergeCell ref="$B$2:$A$1"/> <x:mergeCell ref="D4:E5"/></x:mergeCells>"#;
        let got = add_merge(src, "x:", "F1:G2").unwrap();
        assert_eq!(
            got,
            r#"<x:mergeCells count='3'><x:mergeCell ref="$B$2:$A$1"/> <x:mergeCell ref="D4:E5"/><x:mergeCell ref="F1:G2"/></x:mergeCells>"#
        );
        let got = remove_merge(&got, "a1:b2").unwrap();
        assert_eq!(
            got,
            r#"<x:mergeCells count='2'> <x:mergeCell ref="D4:E5"/><x:mergeCell ref="F1:G2"/></x:mergeCells>"#
        );
        let r = rejection(add_merge(src, "x:", "B2:C3").unwrap_err());
        assert_eq!(
            (r.code.as_str(), r.detail.as_str()),
            (cli::CODE_OPERATION_FAILED, "$B$2:$A$1")
        );
        let one = r#"<mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells>"#;
        assert_eq!(add_merge("<mergeCells/>", "", "A1:B1").unwrap(), one);
        assert_eq!(add_merge("", "", "A1:B1").unwrap(), one);
        assert_eq!(remove_merge(one, "A1:B1").unwrap(), "");
        assert_eq!(
            rejection(remove_merge(one, "A1:C1").unwrap_err()).code,
            cli::CODE_NOT_FOUND
        );
        assert_eq!(
            rejection(remove_merge("", "A1:C1").unwrap_err()).code,
            cli::CODE_NOT_FOUND
        );
        for bad in [
            "<mergeCells><mergeCell/></mergeCells>",
            r#"<mergeCells><mergeCell ref="bogus"/></mergeCells>"#,
            "<mergeCells>",
        ] {
            assert!(add_merge(bad, "", "A1:B1").is_err(), "{bad}");
        }
        assert_eq!(
            add_merge("", "", "x").unwrap_err().to_string(),
            "invalid merge range \"x\""
        );
    }
}
