use crate::*;
use ooxml_tree::ScanNode;

gostd::sentinel! {
    /// errAffected stops the scan of LeavesAlone at the first text that
    /// names the target.
    pub(crate) fn err_affected = "edit: a text names the target"
}

impl Workspace {
    /// LeavesAlone reports whether an op that adjusts references on every
    /// other worksheet may pass over worksheet name, which Sheet refused
    /// with err: err is *Unreadable, and the part is missing or is
    /// well-formed XML in which no element's text and no attribute value is
    /// one that affects reports true for (affects says whether a formula
    /// text names the op's target; the texts tested are a superset of the
    /// sheet's formulas, so a refusal errs towards safety). A defect on a
    /// sheet the op does not need to change never blocks it (contract §10);
    /// a sheet that may hold a reference to adjust still does. The part is
    /// read with tree.ScanString, no tree, and forgotten after.
    pub fn leaves_alone(
        &self,
        name: &str,
        err: &gostd::Error,
        affects: &dyn Fn(&str) -> bool,
    ) -> bool {
        if err.find::<Unreadable>().is_none() {
            return false;
        }
        let Some(ref_) = self.sheet_ref(name) else {
            return false;
        };
        if ref_.kind != SheetKind::KindWorksheet && !ref_.part.is_empty() {
            return false;
        }
        if ref_.part.is_empty() || !self.pkg.has(&ref_.part) {
            return true;
        }
        let Ok(pt) = self.pkg.part(&ref_.part) else {
            return false;
        };
        let alone = match pt.original_shared() {
            Ok(Some(src)) => src.text().is_ok_and(|src| {
                ooxml_tree::scan_borrowed(
                    src,
                    &mut TextVisitor {
                        affects,
                        text: String::new(),
                    },
                )
                .is_ok()
            }),
            _ => false,
        };
        pt.forget();
        alone
    }
}

/// textVisitor tests each attribute value and the text of each element
/// (its text and CDATA between tags, joined) with affects.
pub(crate) struct TextVisitor<'a> {
    pub(crate) affects: &'a dyn Fn(&str) -> bool,
    pub(crate) text: String,
}

impl TextVisitor<'_> {
    /// flush tests the text gathered since the last tag and clears it.
    pub(crate) fn flush(&mut self) -> gostd::Result<()> {
        if self.text.is_empty() {
            return Ok(());
        }
        let hit = (self.affects)(&self.text);
        self.text.clear();
        if hit { Err(err_affected()) } else { Ok(()) }
    }
}

impl<'t> ooxml_tree::ScanVisitor<'t> for TextVisitor<'_> {
    /// Start tests the text before the tag and each attribute value.
    fn start(&mut self, n: ScanNode<'t>) -> gostd::Result<()> {
        self.flush()?;
        for (_, value) in n.attrs_seq() {
            if (self.affects)(&value) {
                return Err(err_affected());
            }
        }
        Ok(())
    }

    /// End tests the text before the end tag.
    fn end(&mut self, _: ScanNode<'t>) -> gostd::Result<()> {
        self.flush()
    }

    /// Leaf gathers text and CDATA; Data is "" for other leaves.
    fn leaf(&mut self, n: ScanNode<'t>) -> gostd::Result<()> {
        self.text.push_str(&n.data());
        Ok(())
    }
}
