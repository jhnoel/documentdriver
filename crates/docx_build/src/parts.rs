use crate::*;
use gostd::{path, strconv};
use ooxml_tree::Node;
use std::cell::RefCell;
use std::rc::Rc;

/// emptyNumbering is a numbering part without definitions.
pub(crate) const EMPTY_NUMBERING: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>";

/// Numbering returns the main document's numbering part, adding an empty
/// one (word/numbering.xml beside the main part) when it has none, a
/// region over its root, and its root. A part that is not a numbering
/// part, or a relationship to one the package lacks, is a
/// *docxedit.UnreadablePartError.
pub fn numbering(
    ws: &docx_edit::Workspace,
) -> std::result::Result<(String, Rc<ooxml_edit::Handle>, Option<Node>), gostd::Error> {
    let part = match ws.numbering_part()? {
        Some(part) => part,
        None => {
            ws.missing_part(ooxml_ctypes::REL_NUMBERING)?;
            let dir = path::dir(ws.document_part());
            let part = format!(
                "/{}",
                path::join(&[dir.strip_prefix('/').unwrap_or(&dir), "numbering.xml"])
            );
            ws.add_part(
                ooxml_ctypes::REL_NUMBERING,
                ooxml_ctypes::CT_WORDPROCESSINGML_NUMBERING,
                &part,
                EMPTY_NUMBERING,
            )?;
            part
        }
    };
    let h = ws.core().part(&part)?;
    let root = ws.tree(&part)?.root();
    if root.is_some_and(|r| !docx_model::is_w(r, "numbering")) {
        return Err(gostd::Error::of(docx_edit::UnreadablePartError {
            part,
            why: "has no w:numbering root".into(),
        }));
    }
    Ok((part, h, root))
}

/// NumberingState is what NewListIn keeps between lists.
struct NumberingState {
    h: Rc<ooxml_edit::Handle>,
    root: Node,
    first_num: Option<Node>,
    cleanup: Option<Node>,
    nums: docx_edit::IDs,
    abstracts: docx_edit::IDs,
}

impl NumberingState {
    /// open reads the numbering part's ids and slots.
    fn open(ws: &docx_edit::Workspace) -> std::result::Result<NumberingState, gostd::Error> {
        let (part, h, root) = numbering(ws)?;
        let nums = ws.num_ids(&part)?;
        let abstracts = ws.abstract_num_ids(&part)?;
        let root = root
            .ok_or_else(|| gostd::errors::new("build: the numbering part has no root element"))?;
        let (first_num, cleanup) = numbering_slots(root);
        Ok(NumberingState {
            h,
            root,
            first_num,
            cleanup,
            nums,
            abstracts,
        })
    }

    /// add writes a definition of levels, with w:numId want when that is
    /// given and free, and returns its w:numId.
    fn add(
        &mut self,
        want: &str,
        levels: &[ListLevel],
    ) -> std::result::Result<String, gostd::Error> {
        let id = match num_id_value(want) {
            Some(id) if self.nums.claim(id) => id,
            _ => self.nums.next_id(),
        };
        let num_id = id.to_string();
        let abs_id = self.abstracts.next_id().to_string();
        let (abs, num) = list_nodes(&self.h, self.root, &num_id, &abs_id, levels)?;
        self.first_num = Some(place_list(
            &self.h,
            self.root,
            abs,
            num,
            self.first_num,
            self.cleanup,
        )?);
        Ok(num_id)
    }
}

/// NewListIn is Lists.New over the workspace's numbering part: a fresh
/// definition of the levels given, the part created on first use. Its
/// w:numId is numID when that is given and free (no lower than the
/// part's next id, and not given before), and otherwise the next free id.
/// The part's ids and slots are read once, on the first list, and kept:
/// the lists of one lowering cost the same however many came before.
pub fn new_list_in(ws: &Rc<docx_edit::Workspace>) -> Rc<NewListFn> {
    let ws = ws.clone();
    let state: RefCell<Option<NumberingState>> = RefCell::new(None);
    Rc::new(move |want, levels| {
        // Taken out while it works, so no borrow is held across the edits.
        let mut st = match state.take() {
            Some(st) => st,
            None => NumberingState::open(&ws)?,
        };
        let id = st.add(want, levels);
        *state.borrow_mut() = Some(st);
        id
    })
}

/// numIDValue is s as a w:numId a definition can take: a decimal from 1
/// to 2147483647 written as Word writes one (no sign, no leading zero).
pub(crate) fn num_id_value(s: &str) -> Option<u64> {
    strconv::parse_uint(s, 10, 31)
        .ok()
        .filter(|&n| n != 0 && n.to_string() == s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn num_ids_are_written_as_word_writes_them() {
        assert_eq!(num_id_value("1"), Some(1));
        assert_eq!(num_id_value("2147483647"), Some(2147483647));
        for s in ["", "0", "01", "+1", "-1", "1 ", "2147483648", "x"] {
            assert_eq!(num_id_value(s), None, "{s:?}");
        }
    }

    /// A new list's ids are one more than the part's largest in the 32-bit
    /// signed range: ids above it do not count.
    #[test]
    fn ids_stay_in_range() {
        let top = u64::MAX - 1;
        let ws = workspace(Some(format!(
            r#"<w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="{top}"/><w:num w:numId="{top}"><w:abstractNumId w:val="{top}"/></w:num></w:numbering>"#
        )));
        let new = new_list_in(&ws);
        let levels = template_levels("decimal", 1);
        let nums: Vec<String> = (0..3).map(|_| new("", &levels).unwrap()).collect();
        assert_eq!(nums, ["1", "2", "3"]);
        let root = ws.tree("/word/numbering.xml").unwrap().root().unwrap();
        let ids = |name: &str, id: &str| -> Vec<String> {
            root.elements_seq()
                .filter(|&n| docx_model::is_w(n, name))
                .map(|n| docx_model::attr_or(n, id).into_owned())
                .collect()
        };
        for got in [ids("abstractNum", "abstractNumId"), ids("num", "numId")] {
            for want in &nums {
                assert!(got.contains(want), "{want} in {got:?}");
            }
        }
    }

    /// A numbering part that is not one, and a relationship to one the
    /// package lacks, are named as unreadable.
    #[test]
    fn unreadable_numbering() {
        for (part, want) in [
            (
                Some(format!(r#"<w:styles xmlns:w="{W}"/>"#)),
                "word/numbering.xml has no w:numbering root",
            ),
            (
                None,
                "word/numbering.xml is missing, though the main document's relationships name it",
            ),
        ] {
            let err = numbering(&workspace(part)).err().unwrap();
            assert!(err.find::<docx_edit::UnreadablePartError>().is_some());
            assert!(err.to_string().ends_with(want), "{err}, want {want}");
        }
        let empty = format!(r#"<w:numbering xmlns:w="{W}"/>"#);
        assert!(numbering(&workspace(Some(empty))).unwrap().2.is_some());
    }

    /// W is the WordprocessingML namespace.
    const W: &str = docx_model::NSW;

    /// workspace is one over a document that relates to word/numbering.xml,
    /// which holds part, or is not in the package for None.
    fn workspace(part: Option<String>) -> Rc<docx_edit::Workspace> {
        let xml = |name: &str, body: String| opc::ZipMember {
            name: name.into(),
            body,
        };
        let mut members = vec![
            xml(
                "[Content_Types].xml",
                format!(
                    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="{}"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{}"/></Types>"#,
                    ooxml_ctypes::CT_PACKAGE_RELATIONSHIPS,
                    ooxml_ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN
                ),
            ),
            xml(
                "_rels/.rels",
                rels(ooxml_ctypes::REL_OFFICE_DOCUMENT, "word/document.xml"),
            ),
            xml(
                "word/_rels/document.xml.rels",
                rels(ooxml_ctypes::REL_NUMBERING, "numbering.xml"),
            ),
            xml(
                "word/document.xml",
                format!(r#"<w:document xmlns:w="{W}"><w:body><w:p/></w:body></w:document>"#),
            ),
        ];
        members.extend(part.map(|part| xml("word/numbering.xml", part)));
        let zip = opc::build_zip(&members).unwrap();
        let pkg = opc::open_bytes(&zip, opc::default_limits()).unwrap();
        docx_edit::new(&pkg, docx_edit::Options::default()).unwrap()
    }

    /// rels is a relationships part with one relationship.
    fn rels(kind: &str, target: &str) -> String {
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{kind}" Target="{target}"/></Relationships>"#
        )
    }
}
