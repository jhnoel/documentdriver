use crate::*;

impl Sheet {
    /// Rel returns relationship rid of the sheet's relationships, and
    /// whether there is one. The error is the relationships part failing to
    /// parse.
    pub fn rel(&self, rid: &str) -> gostd::Result<Option<opc::Relationship>> {
        Ok(self.w.pkg.rels(&self.part_name())?.get(rid))
    }

    /// AddHyperlinkRel adds an external hyperlink relationship (TargetMode
    /// External, ctypes.RelHyperlink) to url to the sheet's relationships,
    /// creating the part when the sheet has none (with a content type
    /// override when the package has no default for .rels; Finish drops it
    /// again when no relationship is left in it), and returns its id.
    pub fn add_hyperlink_rel(&self, url: &str) -> gostd::Result<String> {
        self.declare_rels()?
            .add(ooxml_ctypes::REL_HYPERLINK, url, true)
    }

    /// RemoveRel removes relationship rid from the sheet's relationships, if
    /// it is there.
    pub fn remove_rel(&self, rid: &str) -> gostd::Result<()> {
        let rels = self.w.pkg.rels(&self.part_name())?;
        if rels.get(rid).is_none() {
            return Ok(());
        }
        self.w.core.declare_part(&rels.name());
        rels.remove(rid);
        Ok(())
    }

    /// AttrValuesOutside returns every attribute value (decoded) of the
    /// top-level elements of the sheet other than sheetData and except, as
    /// the overlay leaves them: a superset of the relationship ids they name
    /// (drawing, legacyDrawing, tableParts and the rest), so that a
    /// relationship whose id is not in it is named by none of them.
    /// sheetData holds no relationship ids. An element xmlscan cannot lex is
    /// an error.
    pub fn attr_values_outside(
        &self,
        except: &str,
    ) -> gostd::Result<std::collections::BTreeMap<String, bool>> {
        let mut out = std::collections::BTreeMap::new();
        for l in worksheet_order().keys() {
            if l == "sheetData" || l == except {
                continue;
            }
            let Some(x) = self.element(l)? else {
                continue;
            };
            let mut i = 0;
            while i < x.len() as i64 {
                let t = ooxml_xmlscan::next(&x, i)
                    .map_err(|e| gostd::errorf!(wrap e; "edit: {l}: {e}"))?;
                for a in ooxml_xmlscan::attrs(&x, t) {
                    out.insert(a.value(&x).into_owned(), true);
                }
                i = t.end;
            }
        }
        Ok(out)
    }

    /// Strict reports whether the sheet is in the Strict main namespace.
    pub fn strict(&self) -> bool {
        self.layout().ns == xlsx_sml::NS_STRICT
    }
}
