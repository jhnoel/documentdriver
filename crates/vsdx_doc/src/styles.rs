use crate::*;
use gostd::strconv::atoi;
use ooxml_tree::Node;
use std::rc::Rc;

/// StyleSheet is one StyleSheet of document.xml: its ID, names, the
/// parent style IDs of its three categories (absent parents are
/// HasLine etc. false) and its node, whose cells and sections the
/// inheritance resolver reads.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StyleSheet {
    pub id: u32,
    pub name: String,
    pub name_u: String,
    pub line_style: u32,
    pub fill_style: u32,
    pub text_style: u32,
    pub has_line: bool,
    pub has_fill: bool,
    pub has_text: bool,
    pub node: Node,
}

impl Document {
    /// readStyles reads document.xml's StyleSheets, FaceNames (NameU in
    /// order) and Colors (ColorEntry IX and RGB). A StyleSheet whose ID
    /// repeats, or a ColorEntry whose IX repeats or is below 24, is left out
    /// with a note. Chunk D3.
    pub(crate) fn read_styles(&self, root: impl Into<Option<Node>>) {
        let Some(root) = root.into() else {
            return;
        };
        let part = self.part.borrow().clone();
        if let Some(colors) = child_main(root, "Colors") {
            let mut found = self.colors.borrow_mut();
            for elem in colors.elements_seq() {
                if !is_main(elem, "ColorEntry") {
                    continue;
                }
                let Some(ix) = elem.attr("IX").and_then(|v| atoi(&v).ok()) else {
                    self.note(&part, "color entry IX does not parse");
                    continue;
                };
                if ix < 24 {
                    self.note(&part, "color entry IX below 24");
                    continue;
                }
                if found.contains_key(&ix) {
                    self.note(&part, format!("duplicate color entry IX {ix}"));
                    continue;
                }
                let Some(rgb) = elem.attr("RGB") else {
                    self.note(&part, "color entry has no RGB");
                    continue;
                };
                found.insert(ix, rgb.into_owned());
            }
        }
        if let Some(faces) = child_main(root, vsdx_vsd::ELEM_FACE_NAMES) {
            for elem in faces.elements_seq() {
                if !is_main(elem, "FaceName") {
                    continue;
                }
                let Some(name_u) = elem.attr("NameU") else {
                    self.note(&part, "face name has no NameU");
                    continue;
                };
                self.face_names.borrow_mut().push(name_u.into_owned());
            }
        }
        if let Some(sheets) = child_main(root, vsdx_vsd::ELEM_STYLE_SHEETS) {
            let mut styles = self.styles.borrow_mut();
            for elem in sheets.elements_seq() {
                if !is_main(elem, vsdx_vsd::ELEM_STYLE_SHEET) {
                    continue;
                }
                let Some(id) = uint_attr(elem, "ID") else {
                    self.note(&part, "style sheet id does not parse");
                    continue;
                };
                if styles.contains_key(&id) {
                    self.note(&part, format!("duplicate style sheet id {id}"));
                    continue;
                }
                let line = uint_attr(elem, "LineStyle");
                let fill = uint_attr(elem, "FillStyle");
                let text = uint_attr(elem, "TextStyle");
                let sheet = StyleSheet {
                    id,
                    name: string_attr(elem, "Name"),
                    name_u: string_attr(elem, "NameU"),
                    line_style: line.unwrap_or_default(),
                    fill_style: fill.unwrap_or_default(),
                    text_style: text.unwrap_or_default(),
                    has_line: line.is_some(),
                    has_fill: fill.is_some(),
                    has_text: text.is_some(),
                    node: elem,
                };
                styles.insert(id, Rc::new(sheet));
            }
        }
    }

    /// readCustom sets Recalc from docProps/custom.xml's RecalcDocument
    /// property (found through the package relationships). Chunk D3.
    pub(crate) fn read_custom(&self) {
        let Some(pkg) = &self.pkg else {
            return;
        };
        let root_rels = match pkg.rels("/") {
            Ok(rels) => rels,
            Err(err) => return self.note("/", format!("unreadable: {}", why(&err))),
        };
        let Some(rel) = rel_by_type(&root_rels, ooxml_ctypes::REL_CUSTOM_PROPERTIES) else {
            return;
        };
        let Some(part) = rel_target(&root_rels, &rel) else {
            return self.note("/", "no part");
        };
        if !pkg.has(&part) {
            return self.note(&part, "no part");
        }
        let doc = match part_tree(pkg, &part) {
            Ok(doc) => doc,
            Err(err) => return self.note(&part, format!("unreadable: {}", why(&err))),
        };
        let Some(root) = doc.root().filter(|root| root.local() == "Properties") else {
            return self.note(&part, "not a Properties part");
        };
        let prop = root.elements_seq().find(|p| {
            p.local() == "property" && p.attr("name").is_some_and(|v| v == "RecalcDocument")
        });
        let Some(val) = prop.and_then(|p| p.elements_seq().find(|v| v.local() == "bool")) else {
            return;
        };
        match vsdx_vsd::bool(&val.text()) {
            Some(b) => self.recalc.set(b),
            None => self.note(&part, "RecalcDocument does not parse"),
        }
    }
}
