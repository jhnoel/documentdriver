use crate::*;
use gostd::strings::trim_suffix;
use ooxml_ctypes::REL_OFFICE_DOCUMENT;

// A Strict document (ISO/IEC 29500 Strict: its main part's root in the
// Strict WordprocessingML namespace) keeps that conformance class when
// it is edited: a part added to it is written in the Strict namespaces
// and related by the Strict relationship type, as Word saves one (every
// part and officeDocument relationship of the Strict files of the docx
// corpus, strict.docx among them). Content types are the same in both
// classes.

impl Workspace {
    /// Strict reports whether the main document part is in the Strict
    /// WordprocessingML namespace. A main part that cannot be parsed is not.
    pub fn strict(&self) -> bool {
        self.tree(&self.doc)
            .is_ok_and(|doc| docx_model::is_strict(doc.root()))
    }

    /// RelType returns relationship type rel (a ctypes Rel constant) as the
    /// main document's conformance class names it: in a Strict document a
    /// type of the Transitional officeDocument vocabulary takes the prefix
    /// of the package's own officeDocument relationship (ctypes.Rebase), so
    /// a new header is related by the Strict header type; any other type
    /// (the package's core properties, Microsoft's extension parts) and
    /// every type of a Transitional document is rel itself.
    pub fn rel_type(&self, rel: &str) -> String {
        let transitional =
            trim_suffix(REL_OFFICE_DOCUMENT, ooxml_ctypes::last(REL_OFFICE_DOCUMENT));
        if !rel.starts_with(transitional) || !self.strict() {
            return rel.into();
        }
        let Ok(roots) = self.pkg.rels("/") else {
            return rel.into();
        };
        let root = roots
            .all()
            .into_iter()
            .find(|r| ooxml_ctypes::is(&r.type_, REL_OFFICE_DOCUMENT) && !r.external());
        root.and_then(|r| ooxml_ctypes::rebase(&r.type_, rel))
            .unwrap_or_else(|| rel.into())
    }

    /// PartXML returns empty, a new part's XML whose WordprocessingML and
    /// relationships namespaces are declared in their Transitional URIs, as
    /// the main document's conformance class writes it: in a Strict document
    /// those declarations name the Strict URIs (model.WordML, core.REL).
    pub fn part_xml(&self, empty: &str) -> String {
        let mut out = empty.to_string();
        if self.strict() {
            for ns in [wml(), &ooxml_edit::REL] {
                out = out.replace(
                    &format!("=\"{}\"", ns.uris[0]),
                    &format!("=\"{}\"", ns.uris[1]),
                );
            }
        }
        out
    }
}
