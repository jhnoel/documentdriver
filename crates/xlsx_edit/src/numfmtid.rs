//! The ids styles give number formats by.
use crate::*;
use gostd::Result;

/// num_fmt_id returns the id a style of t gives number format code by: the
/// first built-in id with that code which t does not give another code, else
/// the lowest custom id with it, else the next free custom id, with the
/// <numFmt> to append ("" for an id t has already).
pub(crate) fn num_fmt_id(t: &StyleTable, code: &str) -> Result<(i64, String)> {
    let built_in = (0..164)
        .find(|&i| keeps_built_in(t, i) && xlsx_numfmt::built_in(i).is_some_and(|s| s == code));
    let custom = || t.num_fmts.iter().find(|&(_, s)| s == code).map(|(&n, _)| n);
    if let Some(id) = built_in.or_else(custom) {
        return Ok((id, String::new()));
    }
    let max_id = t
        .num_fmts
        .last_key_value()
        .map_or(163, |(&n, _)| n.max(163));
    if max_id == i64::MAX {
        gostd::bail!("number format id overflow");
    }
    let (id, code) = (max_id + 1, ooxml_xmlscan::escape_attr_minimal(code, b'"'));
    Ok((
        id,
        format!(r#"<numFmt numFmtId="{id}" formatCode="{code}"/>"#),
    ))
}

/// keeps_built_in reports whether id names its built-in number format in t:
/// t's num_fmts do not give it another code.
pub(crate) fn keeps_built_in(t: &StyleTable, id: i64) -> bool {
    t.num_fmts
        .get(&id)
        .is_none_or(|stored| Some(stored) == xlsx_numfmt::built_in(id).as_ref())
}

/// keeps_kind reports whether id shows the kind of value its built-in number
/// format shows in t: a file may give a date id its own date format.
pub(crate) fn keeps_kind(t: &StyleTable, id: i64) -> bool {
    let code = xlsx_numfmt::built_in(id).unwrap_or_default();
    t.num_fmts
        .get(&id)
        .is_none_or(|stored| xlsx_numfmt::classify(stored) == xlsx_numfmt::classify(&code))
}

#[cfg(test)]
mod tests {
    use crate::*;

    /// A built-in number format is written by its id only when the file's
    /// numFmts leave that id its built-in code, or for a written date a code
    /// of the same kind; else by a custom format with the code.
    #[test]
    fn built_in_format_ids() {
        const XF: &str = r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#;
        let cases: [(&[(i64, &str)], i64, i64, bool); 6] = [
            (&[], 14, 2, false),
            (&[(14, "mm-dd-yy"), (2, "0.00")], 14, 2, false),
            (&[(14, "dd/mm/yyyy")], 14, 2, false),
            (&[(14, "dd/mm/yyyy hh:mm"), (2, "yyyy")], 164, 164, true),
            (&[(14, "0.0"), (2, "yyyy")], 164, 164, true),
            (
                &[(14, "0.0"), (2, "yyyy"), (170, "0.00"), (171, "mm-dd-yy")],
                171,
                170,
                false,
            ),
        ];
        for (fmts, date_id, number_id, made) in cases {
            let t = StyleTable {
                num_fmts: fmts.iter().map(|(n, s)| (*n, s.to_string())).collect(),
                xfs: vec![XF.to_string()],
                ..Default::default()
            };
            let date = plan_num_fmt(&t, 0, 14).unwrap();
            let f = CellFormat {
                number_format: Some("0.00".into()),
                ..Default::default()
            };
            let number = plan_format(&t, 0, &f).unwrap();
            for (p, id, code) in [(date, date_id, "mm-dd-yy"), (number, number_id, "0.00")] {
                assert!(
                    p.new_xf.contains(&format!(r#"numFmtId="{id}""#)),
                    "{fmts:?}: {p:?}"
                );
                let want = format!(r#"<numFmt numFmtId="164" formatCode="{code}"/>"#);
                assert_eq!(p.new_num_fmt, if made { want } else { String::new() });
            }
        }
    }
}
