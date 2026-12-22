use crate::*;
use gostd::{bail, errorf};
use std::rc::Rc;

/// themeState is the document's theme part, read on first use: the
/// parsed theme (nil when there is none) and why it could not be read.
#[derive(Clone, Default)]
pub(crate) struct ThemeState {
    pub(crate) read: bool,
    pub(crate) t: Option<Rc<vsdx_theme::Theme>>,
    pub(crate) err: Option<gostd::Error>,
}

impl Document {
    /// Theme returns the document's theme part (MS-VSDX 2.3.3.11: the
    /// target of the document part's theme relationship), parsed on first
    /// use and kept. It returns nil and no error when the document has no
    /// theme relationship, and an error naming the part when the part is
    /// missing, malformed or not a DrawingML theme; the error is the same
    /// on every call.
    pub fn theme(&self) -> std::result::Result<Option<Rc<vsdx_theme::Theme>>, gostd::Error> {
        if !self.theme.borrow().read {
            let (t, err) = match self.read_theme() {
                Ok(t) => (t, None),
                Err(err) => (None, Some(err)),
            };
            *self.theme.borrow_mut() = ThemeState { read: true, t, err };
        }
        let state = self.theme.borrow();
        match &state.err {
            Some(err) => Err(err.clone()),
            None => Ok(state.t.clone()),
        }
    }

    /// readTheme reads the theme part related from the document part.
    pub(crate) fn read_theme(
        &self,
    ) -> std::result::Result<Option<Rc<vsdx_theme::Theme>>, gostd::Error> {
        let Some(pkg) = &self.pkg else {
            return Ok(None);
        };
        let rels = pkg
            .rels(&self.part.borrow())
            .map_err(|err| errorf!(wrap err; "document relationships: {err}"))?;
        let Some(rel) = rel_by_type(&rels, ooxml_ctypes::REL_THEME) else {
            return Ok(None);
        };
        let Some(part) = rel_target(&rels, &rel).filter(|part| pkg.has(part)) else {
            bail!("theme relationship {} has no part", rel.id);
        };
        let t = part_tree(pkg, &part).and_then(|doc| vsdx_theme::parse(doc.root()));
        t.map(Some)
            .map_err(|err| errorf!(wrap err; "theme part {part}: {err}"))
    }
}
