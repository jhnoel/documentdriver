use crate::*;
use gostd::Result;
use gostd::errorf;
use gostd::strings;
use ooxml_xmlscan as xmlscan;

/// OtherExtLst rewrites the formulas of another worksheet's extension
/// list (xml its extLst element as edit.Sheet.Element returns it; sh.Own
/// its name) for e (ruling C9): every xm:f of its x14 conditional
/// formats, validations and sparklines (sheet.ExtLstFormulas) is
/// shifted with sh, as OtherElements shifts the sheet's own conditional
/// formatting and validation formulas. No cell of that sheet moves, so
/// the xm:sqref ranges stay. Stats.Adjusted counts the texts changed;
/// Stats.RefErrors are the first area (no sheet, as RewriteFormulas
/// gives them) of the sqref of each block (an x14 conditional format,
/// validation or sparkline) whose formula gained #REF!, once per block;
/// a block with no sqref, which the x14 schema does not allow, gives
/// none. A formula that does not lex and may name
/// e.Sheet is an *Unlexed. It returns xml itself when nothing changes.
pub fn other_ext_lst(
    xml: &str,
    sh: &xlsx_formula::Sheets,
    e: &xlsx_formula::Edit,
) -> Result<(String, Stats)> {
    if !may_name(xml, &e.sheet) {
        return Ok((xml.to_string(), Stats::default()));
    }
    let mut adjusted = 0i64;
    let mut gained = Vec::new(); // per edit, in order: whether its text gained #REF!
    let mut edits = xlsx_sheet::ext_lst_formulas(xml, &mut |text| {
        if xlsx_formula::validate(text).is_err() {
            if may_name(text, &e.sheet) {
                return Err(gostd::Error::of(Unlexed {
                    text: text.to_string(),
                    ..block_formula("extLst", &sh.own)
                }));
            }
            return Ok(text.to_string());
        }
        let out = xlsx_formula::shift(text, sh, e)?;
        if out != text {
            adjusted += 1;
            gained.push(strings::count(&out, "#REF!") > strings::count(text, "#REF!"));
        }
        Ok(out)
    })?;
    if edits.is_empty() {
        return Ok((
            xml.to_string(),
            Stats {
                adjusted: adjusted.into(),
                ..Default::default()
            },
        ));
    }
    let ref_starts: Vec<i64> = gained
        .iter()
        .zip(&edits)
        .filter(|(g, _)| **g)
        .map(|(_, edit)| edit.start)
        .collect();
    let mut ref_errors = Vec::new();
    if !ref_starts.is_empty() {
        ref_errors = ext_block_areas(xml, &ref_starts)?;
        ref_errors.retain(|area| !area.is_empty());
    }
    let out = xmlscan::apply(xml, &mut edits)?;
    Ok((
        out,
        Stats {
            adjusted: adjusted.into(),
            ref_errors: ref_errors.into(),
        },
    ))
}

/// extFrame is one open element of an extension list in extBlockAreas.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ExtFrame<'a> {
    pub(crate) local: &'a str,
    /// a flagged formula is inside it, not yet reported
    pub(crate) pending: bool,
    /// the text of its sqref child, if any
    pub(crate) sqref: String,
}

/// extBlockAreas returns the first area of the block of each formula
/// text of xml (an extLst element) that starts at one of starts (in
/// increasing order, as sheet.ExtLstFormulas edits give them), once per
/// block, in document order: a block is the nearest element around the
/// formula with an sqref child (an x14 conditionalFormatting,
/// dataValidation or sparkline); "" for a formula with no such element.
pub(crate) fn ext_block_areas(xml: &str, starts: &[i64]) -> Result<Vec<String>> {
    let mut areas = Vec::new();
    let mut stack: Vec<ExtFrame> = Vec::new();
    let mut next = 0;
    let mut pos = 0;
    while pos < xml.len() as i64 {
        let t = xmlscan::next(xml, pos)?;
        pos = t.end;
        match t.kind {
            xmlscan::Kind::StartTag => stack.push(ExtFrame {
                local: t.local(xml),
                ..Default::default()
            }),
            xmlscan::Kind::EndTag => {
                let Some(f) = stack.pop() else {
                    return Err(errorf!("extLst: mismatched tag"));
                };
                if !f.pending {
                    continue;
                }
                if !f.sqref.is_empty() {
                    areas.push(first_field(&f.sqref));
                } else if let Some(around) = stack.last_mut() {
                    around.pending = true;
                } else {
                    areas.push(String::new());
                }
            }
            xmlscan::Kind::Text | xmlscan::Kind::CData => {
                let Some((top, around)) = stack.split_last_mut() else {
                    continue;
                };
                if starts.get(next) == Some(&t.start) {
                    top.pending = true;
                    next += 1;
                }
                if let ("sqref", Some(block)) = (top.local, around.last_mut()) {
                    let text = &xml[t.start as usize..t.end as usize];
                    if t.kind == xmlscan::Kind::CData {
                        block.sqref.push_str(&text[9..text.len() - 3]);
                    } else {
                        block.sqref.push_str(&xmlscan::decode_text(text));
                    }
                }
            }
            _ => {}
        }
    }
    Ok(areas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_formula::EditKind::{self, *};

    fn cf(f: &str) -> String {
        format!(
            r#"<extLst><ext uri="{{78C0D931-6437-407d-A8EE-F0AAD7539E65}}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><x14:conditionalFormattings><x14:conditionalFormatting xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:cfRule type="cellIs" priority="1" operator="equal" id="{{4A026DE0-8B05-4F95-83DB-C0095C3C7D2F}}"><xm:f>{f}</xm:f><x14:dxf><fill><patternFill><bgColor theme="4"/></patternFill></fill></x14:dxf></x14:cfRule><xm:sqref>A1:A3 C1</xm:sqref></x14:conditionalFormatting></x14:conditionalFormattings></ext></extLst>"#
        )
    }

    fn sparklines(f1: &str, f2: &str) -> String {
        format!(
            r#"<extLst><ext uri="{{05C60535-1F16-4fd2-B633-F4F36F0B64E0}}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><x14:sparklineGroups xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><x14:sparklineGroup displayEmptyCellsAs="gap"><x14:colorSeries theme="4"/><x14:sparklines><x14:sparkline><xm:f>{f1}</xm:f><xm:sqref>E1</xm:sqref></x14:sparkline><x14:sparkline><xm:f>{f2}</xm:f><xm:sqref>E2</xm:sqref></x14:sparkline></x14:sparklines></x14:sparklineGroup></x14:sparklineGroups></ext></extLst>"#
        )
    }

    fn shift(xml: &str, kind: EditKind, at: i64, count: i64) -> Result<(String, Stats)> {
        let sh = xlsx_formula::Sheets {
            own: "Data".into(),
            order: vec!["Data".into(), "Other".into()],
        };
        other_ext_lst(
            xml,
            &sh,
            &xlsx_formula::Edit {
                sheet: "Other".into(),
                kind,
                at,
                count,
            },
        )
    }

    #[test]
    fn x14_formulas() {
        for (name, xml, want, (kind, at, count), adjusted, refs) in [
            (
                "cf row insert",
                cf("Other!$A$5"),
                cf("Other!$A$6"),
                (InsertRows, 2, 1),
                1,
                "",
            ),
            (
                "cf row delete",
                cf("Other!$A$5"),
                cf("Other!#REF!"),
                (DeleteRows, 5, 1),
                1,
                "A1:A3",
            ),
            (
                "cf after the references",
                cf("Other!$A$5"),
                cf("Other!$A$5"),
                (InsertRows, 6, 1),
                0,
                "",
            ),
            (
                "sparklines column delete",
                sparklines("Other!A1:C1", "Other!B2"),
                sparklines("Other!A1:B1", "Other!#REF!"),
                (DeleteCols, 2, 1),
                2,
                "E2",
            ),
            (
                "quoted sheet name",
                cf("'Other'!$A$5+1"),
                cf("'Other'!$A$7+1"),
                (InsertRows, 1, 2),
                1,
                "",
            ),
        ] {
            let (got, stats) =
                shift(&xml, kind, at, count).unwrap_or_else(|err| panic!("{name}: {err}"));
            assert_eq!(got, want, "{name}");
            assert_eq!(
                (stats.adjusted.get(), stats.ref_errors.take().join(",")),
                (adjusted, refs.to_string()),
                "{name}"
            );
        }
    }

    #[test]
    fn unlexed_x14_formula() {
        let err = shift(&cf("Other!$A$5&amp;?"), InsertRows, 2, 1).unwrap_err();
        let want = Unlexed {
            target: "sheet:Data".into(),
            where_: "an x14 extension formula on Data".into(),
            text: "Other!$A$5&?".into(),
        };
        assert_eq!(err.with_as(|u: &Unlexed| u.clone()), Some(want));
    }
}
