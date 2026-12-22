use crate::*;
use gostd::Result;
use ooxml_tree::{Document, Node};
use std::rc::Rc;

/// Metadata is what read needs of xl/metadata.xml: for each cellMetadata
/// block (a cell's cm is 1-based into them), whether it marks a dynamic
/// array.
///
/// The chain ([MS-XLSX] §2.6.x; brief "Format facts"):
/// cellMetadata/bk[cm-1]/rc@t is a 1-based index into
/// metadataTypes/metadataType; when that type's name is "XLDAPR",
/// rc@v is a 0-based index into the futureMetadata element whose
/// name is "XLDAPR", whose bk[v]/extLst/ext/xda:dynamicArrayProperties
/// has fDynamic ("1" or "true" is dynamic). The xda namespace is
/// http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Metadata {
    /// dynamic[i] is the answer for cm i+1: 1 dynamic, 0 not dynamic
    /// (a CSE array or another kind of metadata), -1 the chain does not
    /// resolve.
    pub(crate) dynamic: Vec<i8>,
}

/// parseMetadata reads a parsed metadata part. It fails only when root
/// is not <metadata> in a main namespace; any broken link of the chain
/// makes that block -1.
pub(crate) fn parse_metadata(doc: Document) -> Result<Rc<Metadata>> {
    let root = match doc.root() {
        Some(root) if xlsx_sml::is_main(root.space()) && root.local() == "metadata" => root,
        _ => gostd::bail!("metadata: the part has no metadata root"),
    };
    let is = |n: &Node, local: &str| xlsx_sml::is_main(n.space()) && n.local() == local;
    let types: Vec<String> = xlsx_sml::main_child(root, "metadataTypes")
        .into_iter()
        .flat_map(|mt| mt.elements_seq())
        .filter(|n| is(n, "metadataType"))
        .map(|n| n.attr("name").unwrap_or_default().into_owned())
        .collect();
    let future: Vec<i8> = root
        .elements_seq()
        .find(|n| is(n, "futureMetadata") && n.attr("name").is_some_and(|name| name == "XLDAPR"))
        .into_iter()
        .flat_map(|n| n.elements_seq())
        .filter(|bk| is(bk, "bk"))
        .map(dynamic_block)
        .collect();
    let dynamic = xlsx_sml::main_child(root, "cellMetadata")
        .into_iter()
        .flat_map(|cells| cells.elements_seq())
        .filter(|bk| is(bk, "bk"))
        .map(|bk| metadata_block(bk, &types, &future))
        .collect();
    Ok(Rc::new(Metadata { dynamic }))
}

impl Metadata {
    /// ArrayKind is the kind of the t="array" formula whose anchor has cell
    /// metadata cm:
    ///
    /// ```text
    ///     cm == 0                      model.CSE (no metadata: a legacy array)
    ///     block resolves, fDynamic     model.Dynamic
    ///     block resolves, not dynamic  model.CSE
    ///     m nil, cm out of range, or   model.UnknownArray (the caller notes it,
    ///       the chain broken             NoteArray)
    /// ```
    ///
    /// Brief: dynamic vs CSE comes from the metadata, never from
    /// formula.IsDynamicArray.
    pub fn array_kind(&self, cm: i64) -> xlsx_model::ArrayKind {
        if cm == 0 {
            return xlsx_model::ArrayKind::CSE;
        }
        match usize::try_from(cm)
            .ok()
            .and_then(|cm| self.dynamic.get(cm - 1))
        {
            Some(1) => xlsx_model::ArrayKind::Dynamic,
            Some(0..) => xlsx_model::ArrayKind::CSE,
            _ => xlsx_model::ArrayKind::UnknownArray,
        }
    }
}

impl Book {
    /// Metadata returns the workbook's metadata part, parsed on first use
    /// (the workbook's RelSheetMetadata target). It is nil when there is
    /// none, or when it is unreadable (a NotePart note).
    pub fn metadata(&self) -> Option<Rc<Metadata>> {
        if self.meta_done.replace(true) {
            self.meta_note.tell(&self.notes);
            return self.meta.borrow().clone();
        }
        let part = self.target(ooxml_ctypes::REL_SHEET_METADATA);
        if part.is_empty() {
            return None;
        }
        match self.part_tree(&part).and_then(parse_metadata) {
            Ok(meta) => *self.meta.borrow_mut() = Some(meta),
            Err(err) => {
                self.record_limit(&err);
                self.meta_note.fail(
                    &self.notes,
                    &part,
                    "the metadata part cannot be read; array kinds may be unknown",
                );
            }
        }
        self.meta.borrow().clone()
    }
}

/// dynamicBlock resolves one XLDAPR futureMetadata block, or returns -1.
pub(crate) fn dynamic_block(bk: Node) -> i8 {
    const NS_DYNAMIC: &str = "http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray";
    let Some(lst) = xlsx_sml::main_child(bk, "extLst") else {
        return -1;
    };
    for ext in lst.elements_seq() {
        if !xlsx_sml::is_main(ext.space()) || ext.local() != "ext" {
            continue;
        }
        if let Some(pr) = ext.child(NS_DYNAMIC, "dynamicArrayProperties") {
            return match &*pr.attr("fDynamic").unwrap_or_default() {
                "1" | "true" => 1,
                "" | "0" | "false" => 0,
                _ => -1,
            };
        }
    }
    -1
}

/// metadataBlock follows each rc link; any broken link makes it unknown.
pub(crate) fn metadata_block(bk: Node, types: &[String], future: &[i8]) -> i8 {
    let mut result = -1;
    for rc in bk.elements_seq() {
        if !xlsx_sml::is_main(rc.space()) || rc.local() != "rc" {
            continue;
        }
        let index = |attr: &str| {
            xlsx_sml::parse_index(&rc.attr(attr).unwrap_or_default()).map(|i| i as usize)
        };
        let name = match index("t").and_then(|t| types.get(t.checked_sub(1)?)) {
            Some(name) if !name.is_empty() => name,
            _ => return -1,
        };
        let Some(v) = index("v") else { return -1 };
        let mut kind = 0;
        if name == "XLDAPR" {
            match future.get(v) {
                Some(&k) if k >= 0 => kind = k,
                _ => return -1,
            }
        }
        result = result.max(kind);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_model::ArrayKind::{CSE, Dynamic, UnknownArray};

    /// A metadata part whose cellMetadata block 1 (cm="1") is a dynamic
    /// array and block 2 (cm="2") is another kind of metadata.
    const DYNAMIC_METADATA: &str = r#"<metadata xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:xda="http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray"><metadataTypes count="2"><metadataType name="XLDAPR"/><metadataType name="XLRICHVALUE"/></metadataTypes><futureMetadata name="XLDAPR" count="1"><bk><extLst><ext uri="{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}"><xda:dynamicArrayProperties fDynamic="1" fCollapsed="0"/></ext></extLst></bk></futureMetadata><cellMetadata count="2"><bk><rc t="1" v="0"/></bk><bk><rc t="2" v="0"/></bk></cellMetadata></metadata>"#;

    fn parse(s: &'static str) -> Rc<Metadata> {
        parse_metadata(ooxml_tree::parse_string(s).unwrap()).unwrap()
    }

    #[test]
    fn metadata_chain() {
        let m = parse(DYNAMIC_METADATA);
        for (cm, want) in [
            (0, CSE),
            (1, Dynamic),
            (2, CSE),
            (3, UnknownArray),
            (-1, UnknownArray),
        ] {
            assert_eq!(m.array_kind(cm), want, "cm {cm}");
        }
        // A broken chain is unknown, not guessed.
        let m = parse(
            r#"<metadata xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><metadataTypes><metadataType name="XLDAPR"/></metadataTypes><cellMetadata><bk><rc t="1" v="5"/></bk><bk><rc t="7" v="0"/></bk></cellMetadata></metadata>"#,
        );
        assert_eq!(
            (m.array_kind(1), m.array_kind(2)),
            (UnknownArray, UnknownArray)
        );
    }

    #[test]
    fn no_metadata() {
        let none = Metadata::default();
        assert_eq!(
            (
                none.array_kind(0),
                none.array_kind(1),
                none.array_kind(i64::MIN)
            ),
            (CSE, UnknownArray, UnknownArray)
        );
    }
}
