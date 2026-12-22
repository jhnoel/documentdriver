use crate::*;
use gostd::Result;
use gostd::strings::{equal_fold, trim, trim_space};
use ooxml_tree::ScanNode;
use ooxml_xmlscan::{AttrEdit, Edit, Kind};
use std::borrow::Cow;
use std::collections::HashMap;

/// DuplicateSheetXML returns a worksheet's text (src, as edit.Sheet.Text
/// gives it) as its copy stores it: every sheetView of the sheetViews
/// before sheetData loses tabSelected (the copy's tab is not selected;
/// the source keeps its own), sheetPr loses codeName (a code name is
/// unique in a workbook; Excel gives a sheet without one a name of its
/// own when it needs one), and every per-object GUID outside sheetData
/// is replaced by a fresh one from guid (an ids.Source's GUID): the uid
/// attributes of Excel's revision namespaces (xr:uid, xr2:uid, xr3:uid,
/// on the worksheet, autoFilter, dataValidation, hyperlink,
/// sparklineGroup and any other element), the id of an x14:cfRule and
/// the text of an x14:id. One source GUID gets one fresh GUID, so a main
/// rule's x14:id and the x14:cfRule it names still match; braces and
/// their absence are kept. Other GUIDs (an ext's uri, which names the
/// extension; a customSheetView's guid, which the workbook's custom view
/// of the same guid owns) stay. Nothing else changes: sheetData's bytes
/// are copied as they are and never scanned, so the cost is the rest of
/// the sheet plus one copy. Errors: markup the tokenizer refuses.
pub fn duplicate_sheet_xml(src: &str, guid: &mut dyn FnMut() -> String) -> Result<String> {
    let span = sheet_data_span(src)?;
    let skel = match span {
        Some((start, end)) => Cow::Owned([&src[..start as usize], &src[end as usize..]].concat()),
        None => Cow::Borrowed(src),
    };
    let mut v = DupVisitor {
        src: &skel,
        data_at: span.map_or(skel.len() as i64 + 1, |(start, _)| start),
        ns: Default::default(),
        path: Vec::new(),
        in_id: false,
        guids: GuidMap {
            next: guid,
            m: HashMap::new(),
        },
        edits: Vec::new(),
    };
    ooxml_tree::scan_borrowed(&skel, &mut v)?;
    let mut edits = v.edits;
    if let Some((start, end)) = span {
        for e in edits.iter_mut().filter(|e| e.start >= start) {
            e.start += end - start;
            e.end += end - start;
        }
    }
    ooxml_xmlscan::apply(src, &mut edits)
}

/// sheetDataSpan returns the byte span of the worksheet's sheetData
/// element in src (a child of the root, by local name), or None when
/// it has none. The walk reads only the root's start tag and skips each
/// child whole. Errors: markup xmlscan cannot lex, and an element that
/// does not close.
pub(crate) fn sheet_data_span(src: &str) -> Result<Option<(i64, i64)>> {
    let mut in_root = false;
    let mut i = 0;
    while i < src.len() as i64 {
        let t = ooxml_xmlscan::next(src, i)?;
        i = t.end;
        match t.kind {
            Kind::StartTag if !in_root => {
                in_root = true;
                continue;
            }
            Kind::EmptyTag if !in_root => return Ok(None),
            Kind::StartTag | Kind::EmptyTag => {}
            Kind::EndTag => return Ok(None),
            _ => continue,
        }
        let (_, end) = ooxml_xmlscan::element_end(src, t)?;
        if t.local(src) == "sheetData" {
            return Ok(Some((t.start, end)));
        }
        i = end;
    }
    Ok(None)
}

/// dupVisitor is DuplicateSheetXML's tree.Scan visitor over the sheet
/// without its sheetData: it collects the tag and text edits the copy
/// needs, at offsets of src.
pub(crate) struct DupVisitor<'a> {
    pub(crate) src: &'a str,
    /// where sheetData was: views and sheetPr only before it
    pub(crate) data_at: i64,
    pub(crate) ns: ooxml_tree::ScanStack<'a>,
    /// local names of the open elements
    pub(crate) path: Vec<&'a str>,
    /// inside an x14:id
    pub(crate) in_id: bool,
    pub(crate) guids: GuidMap<'a>,
    pub(crate) edits: Vec<Edit>,
}

impl<'a> ooxml_tree::ScanVisitor<'a> for DupVisitor<'a> {
    /// Start edits element n's start tag when it carries a codeName or
    /// tabSelected to drop or a GUID to replace, and notes an x14:id.
    fn start(&mut self, n: ScanNode<'a>) -> Result<()> {
        self.ns.push(n);
        let local = n.local();
        let x14 = self.ns.space(n) == xlsx_sml::NSX14;
        let depth = self.path.len();
        self.path.push(local);
        let at = n.span().0;
        let mut edits = Vec::new();
        if at < self.data_at {
            let mut remove = |name: &str| {
                edits.push(AttrEdit {
                    name: name.into(),
                    remove: true,
                    ..Default::default()
                })
            };
            if depth == 1 && local == "sheetPr" && n.attr("codeName").is_some() {
                remove("codeName");
            }
            if depth == 2
                && local == "sheetView"
                && self.path[1] == "sheetViews"
                && n.attr("tabSelected").is_some()
            {
                remove("tabSelected");
            }
        }
        for (attr, was) in n.attrs_seq() {
            let object_id = match attr.split_once(':') {
                Some(("xmlns", _)) => false,
                Some((prefix, "uid")) => self.ns.lookup(prefix).is_some_and(xlsx_sml::is_revision),
                Some(_) => false,
                None => x14 && local == "cfRule" && attr == "id",
            };
            if !object_id {
                continue;
            }
            if let Some(value) = self.guids.fresh(&was) {
                edits.push(AttrEdit {
                    name: attr.to_string(),
                    value,
                    remove: false,
                });
            }
        }
        self.in_id = x14 && local == "id";
        if edits.is_empty() {
            return Ok(());
        }
        let t = ooxml_xmlscan::next(self.src, at)?;
        let text = ooxml_xmlscan::edit_tag(self.src, t, &edits)?;
        self.edits.push(Edit {
            start: t.start,
            end: t.end,
            text,
        });
        Ok(())
    }

    /// End closes element n.
    fn end(&mut self, _: ScanNode<'a>) -> Result<()> {
        self.ns.pop();
        self.path.pop();
        self.in_id = false;
        Ok(())
    }

    /// Leaf replaces the GUID an x14:id holds (its text, spaces around it
    /// kept).
    fn leaf(&mut self, n: ScanNode<'a>) -> Result<()> {
        if !self.in_id || n.kind() != ooxml_tree::Kind::TextNode {
            return Ok(());
        }
        let (start, end) = n.span();
        let raw = &self.src[start as usize..end as usize];
        let core = trim_space(raw);
        let Some(text) = self.guids.fresh(core) else {
            return Ok(());
        };
        let start = start + raw.find(core).unwrap_or(0) as i64;
        self.edits.push(Edit {
            start,
            end: start + core.len() as i64,
            text,
        });
        Ok(())
    }
}

/// guidMap gives each GUID of a copied sheet one fresh GUID from next,
/// so that references between two copied objects stay paired.
pub(crate) struct GuidMap<'a> {
    pub(crate) next: &'a mut dyn FnMut() -> String,
    pub(crate) m: HashMap<String, String>,
}

impl GuidMap<'_> {
    /// fresh returns the fresh GUID for old, in old's form (braced or bare),
    /// and false when old is not a GUID (8-4-4-4-12 hex digits, optionally
    /// in braces), which stays as it is. Case does not tell GUIDs apart.
    pub(crate) fn fresh(&mut self, old: &str) -> Option<String> {
        let braced = old
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .filter(|s| s.len() == 36);
        let core = braced.unwrap_or(old);
        if !is_guid(core) {
            return None;
        }
        let next = &mut self.next;
        let n = self
            .m
            .entry(ascii::lower(core))
            .or_insert_with(|| trim(&next(), "{}").to_string());
        Some(if braced.is_some() {
            format!("{{{n}}}")
        } else {
            n.clone()
        })
    }
}

/// isGUID reports whether s is a GUID's 36 characters: hex digits in
/// groups of 8, 4, 4, 4 and 12, joined by hyphens.
pub(crate) fn is_guid(s: &str) -> bool {
    s.len() == 36
        && s.char_indices().all(|(i, r)| match i {
            8 | 13 | 18 | 23 => r == '-',
            _ => ascii::is_hex(r),
        })
}

/// DuplicateNameText returns the formula of a sheet-scoped defined name
/// of sheet from as its copy on sheet to stores it: every reference
/// qualified by from alone (Budget!A1, 'Budget'!$A$1:$C$9, Budget!Name)
/// names to instead, so that the copy's print area, filter range and
/// other names point at the copy, as Excel copies them. A 3-D span
/// (Jan:Budget!A1), a reference to another workbook and text in strings
/// stay as they are. ok is false when text does not lex cleanly
/// (formula.Validate) and names from in its bytes, and when the rewrite
/// would not read back as the same references (the caller refuses);
/// text that does not lex and does not name from is returned as it is.
pub fn duplicate_name_text(text: &str, from: &str, to: &str) -> Option<String> {
    use xlsx_formula::Kind;
    if xlsx_formula::validate(text).is_err() {
        return if name_in_bytes(text, from) {
            None
        } else {
            Some(text.to_string())
        };
    }
    let toks = xlsx_formula::lex(text);
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    for t in &toks {
        if matches!(t.kind, Kind::Ref | Kind::Name | Kind::Func)
            && let Some((p, rest)) = xlsx_formula::split_qualified(t.text)
            && p.has_sheet()
            && !p.has_book
            && !p.three_d()
            && equal_fold(&p.first, from)
        {
            out.push_str(&xlsx_formula::sheet_prefix(to, ""));
            out.push_str(rest);
            changed = true;
            continue;
        }
        out.push_str(t.text);
    }
    if !changed {
        return Some(text.to_string());
    }
    // The rewrite must lex into the same tokens, the renamed ones now
    // qualified by to alone.
    let same = xlsx_formula::validate(&out).is_ok()
        && xlsx_formula::lex(&out)
            .iter()
            .map(|t| t.kind)
            .eq(toks.iter().map(|t| t.kind));
    same.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A GUID source that counts: {00000000-0000-0000-0000-000000000001}, 2, ...
    fn seq_guids() -> impl FnMut() -> String {
        let mut n = 0;
        move || {
            n += 1;
            format!("{{00000000-0000-0000-0000-{n:012}}}")
        }
    }

    #[test]
    fn drops_selection_and_code_name() {
        let ns = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main""#;
        let cases = [
            (
                format!(
                    r#"<?xml version="1.0"?><worksheet {ns}><sheetPr codeName="Sheet1"><tabColor rgb="FF0000"/></sheetPr><dimension ref="A1"/><sheetViews><sheetView tabSelected="1" workbookViewId="0"><pane ySplit="1" topLeftCell="A2" state="frozen"/><selection pane="bottomLeft"/></sheetView><sheetView tabSelected="1" workbookViewId="1"/></sheetViews><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>tabSelected="1"</t></is></c></row></sheetData><sheetViews><sheetView tabSelected="1"/></sheetViews></worksheet>"#
                ),
                format!(
                    r#"<?xml version="1.0"?><worksheet {ns}><sheetPr><tabColor rgb="FF0000"/></sheetPr><dimension ref="A1"/><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" state="frozen"/><selection pane="bottomLeft"/></sheetView><sheetView workbookViewId="1"/></sheetViews><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>tabSelected="1"</t></is></c></row></sheetData><sheetViews><sheetView tabSelected="1"/></sheetViews></worksheet>"#
                ),
            ),
            (
                // a prefixed worksheet, an empty sheetPr kept, a sheetView without the attribute
                r#"<x:worksheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:sheetPr codeName='A&amp;B' filterMode="0"/><x:sheetViews><x:sheetView workbookViewId="0"/></x:sheetViews><x:sheetData/></x:worksheet>"#.to_string(),
                r#"<x:worksheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:sheetPr filterMode="0"/><x:sheetViews><x:sheetView workbookViewId="0"/></x:sheetViews><x:sheetData/></x:worksheet>"#.to_string(),
            ),
            (format!(r#"<worksheet {ns}><dimension ref="A1"/></worksheet>"#), format!(r#"<worksheet {ns}><dimension ref="A1"/></worksheet>"#)),
            (
                // tabSelected outside sheetViews is not a view's
                format!(r#"<worksheet {ns}><customSheetViews><customSheetView tabSelected="1"/></customSheetViews><sheetData/></worksheet>"#),
                format!(r#"<worksheet {ns}><customSheetViews><customSheetView tabSelected="1"/></customSheetViews><sheetData/></worksheet>"#),
            ),
        ];
        for (src, want) in &cases {
            assert_eq!(
                &duplicate_sheet_xml(src, &mut seq_guids()).unwrap(),
                want,
                "{src}"
            );
        }
        for bad in [
            "<worksheet><sheetViews><sheetView></worksheet>",
            "<worksheet><sheetPr",
        ] {
            assert!(duplicate_sheet_xml(bad, &mut seq_guids()).is_err(), "{bad}");
        }
    }

    #[test]
    fn replaces_object_guids() {
        let cf = "{BBBBBBBB-0000-0000-0000-000000000002}";
        let src = [
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main" xmlns:xr="http://schemas.microsoft.com/office/spreadsheetml/2014/revision" xmlns:xr2="http://schemas.microsoft.com/office/spreadsheetml/2015/revision2" xmlns:o="urn:other" xr:uid="{AAAAAAAA-0000-0000-0000-000000000001}">"#,
            r#"<sheetViews><sheetView tabSelected="1" workbookViewId="0"/></sheetViews>"#,
            r#"<sheetData><row r="1" xr:uid="{CCCCCCCC-0000-0000-0000-000000000003}"><c r="A1" t="inlineStr"><is><t>{AAAAAAAA-0000-0000-0000-000000000001}</t></is></c></row></sheetData>"#,
            r#"<autoFilter ref="A1:B2" xr:uid="DDDDDDDD-0000-0000-0000-000000000004"/>"#,
            r#"<customSheetViews><customSheetView guid="{EEEEEEEE-0000-0000-0000-000000000005}"/></customSheetViews>"#,
            r#"<conditionalFormatting sqref="A1"><cfRule type="dataBar" priority="1"><extLst><ext uri="{B025F937-C7B1-47D3-B67F-A62EFF666E3E}"><x14:id>"#,
            cf,
            r#"</x14:id></ext></extLst></cfRule></conditionalFormatting>"#,
            r#"<hyperlinks><hyperlink ref="A1" r:id="rId1" xr:uid="{AAAAAAAA-0000-0000-0000-000000000001}" o:uid="{12345678-0000-0000-0000-000000000007}"/></hyperlinks>"#,
            r#"<extLst><ext uri="{78C0D931-6437-407d-A8EE-F0AAD7539E65}"><x14:cfRule type="dataBar" id="{bbbbbbbb-0000-0000-0000-000000000002}"/><x14:sparklineGroup xr2:uid="{99999999-0000-0000-0000-000000000008}" xr:uid="not-a-guid"/></ext></extLst></worksheet>"#,
        ]
        .concat();
        let want = src
            .replace(
                r#"xr:uid="{AAAAAAAA-0000-0000-0000-000000000001}""#,
                r#"xr:uid="{00000000-0000-0000-0000-000000000001}""#,
            )
            .replace(r#" tabSelected="1""#, "")
            .replace(
                "DDDDDDDD-0000-0000-0000-000000000004",
                "00000000-0000-0000-0000-000000000002",
            )
            .replace(cf, "{00000000-0000-0000-0000-000000000003}")
            .replace(
                "{bbbbbbbb-0000-0000-0000-000000000002}",
                "{00000000-0000-0000-0000-000000000003}",
            )
            .replace(
                "{99999999-0000-0000-0000-000000000008}",
                "{00000000-0000-0000-0000-000000000004}",
            );
        assert_eq!(duplicate_sheet_xml(&src, &mut seq_guids()).unwrap(), want);
    }

    #[test]
    fn guid_forms() {
        let mut next = seq_guids();
        let mut m = GuidMap {
            next: &mut next,
            m: HashMap::new(),
        };
        let one = "00000000-0000-0000-0000-000000000001";
        assert_eq!(
            m.fresh("ABCDEF01-0000-0000-0000-000000000001").as_deref(),
            Some(one)
        );
        assert_eq!(
            m.fresh("{abcdef01-0000-0000-0000-000000000001}"),
            Some(format!("{{{one}}}"))
        );
        for bad in [
            "",
            "{}",
            "{abcdef01-0000-0000-0000-000000000001",
            "abcdef01-0000-0000-0000-00000000000g",
            "abcdef0100000-0000-0000-000000000001",
            "{abcdef01-0000-0000-0000-0000000000é}",
        ] {
            assert_eq!(m.fresh(bad), None, "{bad}");
        }
    }

    #[test]
    fn name_text() {
        for (text, to, want) in [
            ("Budget!$A$1:$C$9", "Copy", Some("Copy!$A$1:$C$9")),
            ("'Budget'!$A$1", "Copy", Some("Copy!$A$1")),
            ("budget!$A$1", "Copy", Some("Copy!$A$1")),
            ("Budget!$A$1", "My Copy", Some("'My Copy'!$A$1")),
            ("Budget!$A$1", "O'Neil", Some("'O''Neil'!$A$1")),
            (
                "Budget!$A:$A,Budget!$1:$1",
                "Copy",
                Some("Copy!$A:$A,Copy!$1:$1"),
            ),
            (
                "SUM(Budget!A1,Other!B2)",
                "Copy",
                Some("SUM(Copy!A1,Other!B2)"),
            ),
            ("Budget!Local*2", "Copy", Some("Copy!Local*2")),
            ("SUM(Jan:Budget!A1)", "Copy", Some("SUM(Jan:Budget!A1)")),
            ("[1]Budget!A1", "Copy", Some("[1]Budget!A1")),
            (
                r#""Budget!A1"&Other!A1"#,
                "Copy",
                Some(r#""Budget!A1"&Other!A1"#),
            ),
            ("0.2", "Copy", Some("0.2")),
            ("Budget!#REF!", "Copy", Some("Copy!#REF!")),
            ("Other!A1+(", "Copy", Some("Other!A1+(")), // invalid, does not name it
            ("Budget!A1+(", "Copy", None),
        ] {
            assert_eq!(
                duplicate_name_text(text, "Budget", to).as_deref(),
                want,
                "{text} to {to}"
            );
        }
    }
}
