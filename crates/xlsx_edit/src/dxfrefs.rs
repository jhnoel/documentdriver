use crate::*;
use gostd::{Error, Result};
use ooxml_tree::ScanNode;
use std::collections::BTreeMap;

/// dxfRootRel returns the SpreadsheetML root element of the parts a
/// workbook reaches through a relationship of type rel that can hold an
/// ST_DxfId attribute (the schema's roots whose content reaches one:
/// TestDxfAttrsFromSchema), and false for every other type. A macro
/// sheet is a worksheet.
pub(crate) fn dxf_root_rel(rel: &str) -> Option<&'static str> {
    [
        (ooxml_ctypes::REL_WORKSHEET, "worksheet"),
        (ooxml_ctypes::REL_XL_MACROSHEET, "worksheet"),
        (ooxml_ctypes::REL_DIALOGSHEET, "dialogsheet"),
        (ooxml_ctypes::REL_TABLE, "table"),
        (ooxml_ctypes::REL_PIVOT_TABLE, "pivotTableDefinition"),
        (ooxml_ctypes::REL_QUERY_TABLE, "queryTable"),
        (ooxml_ctypes::REL_STYLES, "styleSheet"),
    ]
    .into_iter()
    .find(|&(want, _)| ooxml_ctypes::is(rel, want))
    .map(|(_, root)| root)
}

/// DxfRef is one ST_DxfId attribute in a part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DxfRef {
    /// Part is the part's name; Element and Attr the element's and the
    /// attribute's local names; Value the attribute's value as stored
    /// (decoded).
    pub part: String,
    pub element: String,
    pub attr: String,
    pub value: String,
    /// Sqref is a cfRule's conditionalFormatting sqref as stored, "" for
    /// another element.
    pub sqref: String,
}

impl DxfRef {
    /// What names what holds the reference, in plan terms: "a conditional
    /// format", "a table", "a table style", "a sort", "a filter" or "a pivot
    /// table".
    pub fn what(&self) -> &'static str {
        match self.element.as_str() {
            "cfRule" => "a conditional format",
            "table" | "tableColumn" => "a table",
            "tableStyleElement" => "a table style",
            "sortCondition" => "a sort",
            "colorFilter" => "a filter",
            _ => "a pivot table",
        }
    }
}

/// dxfScan is the tree.Scan visitor of scanDxfRefs: it reports every
/// ST_DxfId attribute of an element in a SpreadsheetML main namespace
/// (Transitional or Strict), with the sqref of the conditionalFormatting
/// it is in.
#[derive(Default)]
pub(crate) struct DxfScan<'a> {
    pub(crate) ns: ooxml_tree::ScanStack<'a>,
    pub(crate) part: String,
    pub(crate) sqref: String,
    pub(crate) refs: Vec<DxfRef>,
}

impl<'a> ooxml_tree::ScanVisitor<'a> for DxfScan<'a> {
    /// Start records the element's ST_DxfId attributes.
    fn start(&mut self, n: ScanNode<'a>) -> Result<()> {
        self.ns.push(n);
        if !xlsx_sml::is_main(self.ns.space(n)) {
            return Ok(());
        }
        let local = n.local();
        if local == "conditionalFormatting" {
            self.sqref = n.attr("sqref").unwrap_or_default().into_owned();
        }
        for (name, value) in n.attrs_seq() {
            if xlsx_sml::is_dxf_attr(local, name) {
                self.refs.push(DxfRef {
                    part: self.part.clone(),
                    element: local.to_string(),
                    attr: name.to_string(),
                    value: value.into_owned(),
                    sqref: if local == "cfRule" {
                        self.sqref.clone()
                    } else {
                        String::new()
                    },
                });
            }
        }
        Ok(())
    }

    /// End pops the element's namespace declarations.
    fn end(&mut self, _n: ScanNode<'a>) -> Result<()> {
        self.ns.pop();
        Ok(())
    }

    /// Leaf ignores text and other leaves.
    fn leaf(&mut self, _n: ScanNode<'a>) -> Result<()> {
        Ok(())
    }
}

/// scanDxfRefs returns the ST_DxfId attributes of src, the text of part,
/// in document order, read with tree.ScanString (no tree, so a
/// worksheet's sheetData is never parsed); a text without "xfId" holds
/// none and is not tokenised. ok is false when src is not well formed:
/// the caller skips the part, since no consumer can read a reference
/// from it (contract §10: a defect elsewhere never blocks an op).
pub(crate) fn scan_dxf_refs(part: &str, src: &str) -> Option<Vec<DxfRef>> {
    if !src.contains("xfId") {
        return Some(Vec::new());
    }
    let mut v = DxfScan {
        part: part.to_string(),
        ..Default::default()
    };
    ooxml_tree::scan_borrowed(src, &mut v).ok()?;
    Some(v.refs)
}

/// sheetDxfRefs returns the ST_DxfId attributes of open sheet s as the
/// plan's edits leave it: its top-level elements other than sheetData
/// (which holds none), the overlay's in place of the base's, between
/// the base's own root start and end tags (so in the scope of its
/// declarations). ok is false when they are not well formed.
pub(crate) fn sheet_dxf_refs(s: &Sheet) -> Option<Vec<DxfRef>> {
    let lay = s.lay.borrow().clone()?;
    let mut b = String::new();
    let mut copy = |from: i64, to: i64| b.push_str(&s.base.borrow()[from as usize..to as usize]);
    copy(0, lay.content_start);
    for c in &lay.children {
        if c.local == "sheetData" || s.elems.borrow().contains_key(&*c.local) {
            continue;
        }
        copy(c.start, c.end);
    }
    for x in s.elems.borrow().values() {
        b.push_str(x);
    }
    b.push_str(&s.base.borrow()[lay.content_end as usize..]);
    let part = s.ref_.borrow().part.clone();
    scan_dxf_refs(&part, &b)
}

impl Workspace {
    /// partDxfRefs returns the ST_DxfId attributes of part name as the plan
    /// has left it: an open sheet through sheetDxfRefs, any other part
    /// through partText. ok is false for a part that cannot be read or is
    /// not well formed. A read past the package's limits is an error
    /// (opc.ErrLimit), never a skipped part.
    pub(crate) fn part_dxf_refs(&self, name: &str) -> Result<Option<Vec<DxfRef>>> {
        let open = self.open.borrow().get(&opc::part_key(name)).cloned();
        if let Some(s) = open {
            return Ok(sheet_dxf_refs(&s));
        }
        let mut refs = None;
        self.part_text_(name, &mut |src| refs = scan_dxf_refs(name, src))?;
        Ok(refs)
    }

    /// partText calls fn with the text of part name, a part no sheet holds
    /// open, as the plan has left it: a part the plan changed or added from
    /// its current bytes, any other from its original string, forgotten
    /// after fn returns (opc.Part.Forget), so a pass over every worksheet
    /// holds one at a time. It reports false, without calling fn, for a
    /// part that cannot be read; a read past the package's limits is an
    /// error (opc.ErrLimit).
    pub(crate) fn part_text_(&self, name: &str, fn_: &mut dyn FnMut(&str)) -> Result<bool> {
        let Ok(pt) = self.pkg.part(name) else {
            return Ok(false);
        };
        let read = pt.modified().and_then(|changed| {
            let read = current_text(&pt, changed, fn_);
            if !changed {
                pt.forget();
            }
            read
        });
        match read {
            Ok(()) => Ok(true),
            Err(err) => limit_err(err).map(|()| false),
        }
    }
}

/// current_text calls fn_ with the text of pt: its original string, or
/// its current bytes when the plan changed or added it.
fn current_text(pt: &opc::Part, changed: bool, fn_: &mut dyn FnMut(&str)) -> Result<()> {
    if !changed && let Some(src) = pt.original_shared()? {
        match src.text() {
            Ok(src) => fn_(src),
            // Not well formed, which its readers see for themselves.
            Err(_) => fn_(&(text_of(pt.original()?) + "<")),
        }
        return Ok(());
    }
    fn_(&text_of(pt.bytes()?));
    Ok(())
}

/// limitErr returns err when it is the package's read limit
/// (opc.ErrLimit), and nil for any other read error (the part is
/// skipped).
pub(crate) fn limit_err(err: Error) -> Result<()> {
    if err.is(&opc::err_limit()) {
        return Err(err);
    }
    Ok(())
}

impl Workspace {
    /// dxfRefs calls fn with every ST_DxfId attribute of the parts the
    /// workbook reaches through relationships that can hold one
    /// (dxfRootRel), part by part in part key order, each part's in document
    /// order. A part that cannot be read is skipped (partDxfRefs); the
    /// package's read limits are an error.
    pub(crate) fn dxf_refs(&self, fn_: &mut dyn FnMut(DxfRef)) -> Result<()> {
        let mut parts = BTreeMap::new();
        self.reach(
            "/",
            "",
            Some(&mut |r, target| {
                if dxf_root_rel(&r.type_).is_some() {
                    parts.insert(opc::part_key(target), target.to_string());
                }
            }),
        );
        for part in parts.values() {
            for r in self.part_dxf_refs(part)?.unwrap_or_default() {
                fn_(r);
            }
        }
        Ok(())
    }

    /// dxfScanFrom returns the dxfs indexes of at least from that a
    /// reference in the workbook names, each with the first reference
    /// naming it (dxfRefs order).
    pub(crate) fn dxf_scan_from(&self, from: i64) -> Result<BTreeMap<i64, DxfRef>> {
        let mut named = BTreeMap::new();
        self.dxf_refs(&mut |r| {
            if let Some(id) = xlsx_sml::parse_index(&r.value).filter(|&id| id >= from) {
                named.entry(id).or_insert(r);
            }
        })?;
        Ok(named)
    }
}

/// DxfTaken is WithDxf's error for a format it would append at index ID
/// of the dxfs list when a reference the workbook already holds (Ref)
/// names that index: the reference would take the plan's format
/// (ruling C13). The op refuses with unreadable_target at the rule's
/// dxf.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DxfTaken {
    pub id: i64,
    pub ref_: DxfRef,
}

impl gostd::ErrorValue for DxfTaken {
    fn message(&self) -> String {
        format!(
            "{} the plan does not edit names dxfs entry {}, which does not exist; the tool does not add a format there",
            self.ref_.what(),
            self.ref_.value
        )
    }
}

impl Styles {
    /// dxfNamedAt returns *DxfTaken when a reference the workbook holds
    /// names dxfs index id, the index WithDxf is about to append at. The
    /// plan's first append scans the workbook once (dxfScanFrom from id, the
    /// end of the list as the input had it) and keeps the result; a later
    /// append that hits it scans again, so a reference the plan has removed
    /// since no longer blocks, and keeps the new result.
    pub(crate) fn dxf_named_at(&self, id: i64) -> Result<()> {
        if !self.named.borrow().done {
            let ids = self.w.dxf_scan_from(id)?;
            *self.named.borrow_mut() = DxfNamedSet {
                done: true,
                from: id,
                ids,
            };
        }
        if !self.named.borrow().ids.contains_key(&id) {
            return Ok(());
        }
        let from = self.named.borrow().from;
        let ids = self.w.dxf_scan_from(from)?;
        let hit = ids.get(&id).cloned();
        self.named.borrow_mut().ids = ids;
        match hit {
            Some(ref_) => Err(Error::of(DxfTaken { id, ref_ })),
            None => Ok(()),
        }
    }
}

/// dxfNamedSet is the result of the plan's scan for references at or
/// past the end of the dxfs list (dxfNamedAt).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DxfNamedSet {
    /// done is set once the scan has run; from is the index it started
    /// at and ids what it found.
    pub(crate) done: bool,
    pub(crate) from: i64,
    pub(crate) ids: BTreeMap<i64, DxfRef>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(src: &str) -> Option<Vec<[String; 4]>> {
        let refs = scan_dxf_refs("/s.xml", src)?;
        assert!(refs.iter().all(|r| r.part == "/s.xml"));
        Some(
            refs.into_iter()
                .map(|r| [r.element, r.attr, r.value, r.sqref])
                .collect(),
        )
    }

    /// Every ST_DxfId attribute of a SpreadsheetML element (Transitional or
    /// Strict, any prefix), a cfRule with its sqref, and none in another
    /// namespace; a text that is not well formed is skipped whole.
    #[test]
    fn scans_references() {
        let main = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main""#;
        let src = format!(
            r#"<worksheet {main} xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main"><sheetData><row r="1"><c r="A1" s="1"/></row></sheetData><autoFilter ref="A1:A2"><filterColumn colId="0"><colorFilter dxfId="4"/></filterColumn></autoFilter><conditionalFormatting sqref="A1:A5 C1"><cfRule type="uniqueValues" dxfId="&#55;" priority="1"/></conditionalFormatting><extLst><ext uri="{{X}}"><x14:cfRule dxfId="9"/></ext></extLst></worksheet>"#
        );
        let want = [
            ["colorFilter", "dxfId", "4", ""],
            ["cfRule", "dxfId", "7", "A1:A5 C1"],
        ];
        assert_eq!(found(&src).unwrap(), want);
        let strict = r#"<s:table xmlns:s="http://purl.oclc.org/ooxml/spreadsheetml/main" id="1" dataDxfId="2" headerRowCellStyle="x"><s:tableColumns><s:tableColumn id="1" totalsRowDxfId="3"/></s:tableColumns></s:table>"#;
        let want = [
            ["table", "dataDxfId", "2", ""],
            ["tableColumn", "totalsRowDxfId", "3", ""],
        ];
        assert_eq!(found(strict).unwrap(), want);
        assert_eq!(
            found(&format!(r#"<worksheet {main}><cfRule dxfId="1">"#)),
            None
        );
    }
}
