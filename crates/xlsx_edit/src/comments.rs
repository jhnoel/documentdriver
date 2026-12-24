use crate::*;
use gostd::path;
use ooxml_ctypes as ctypes;
use std::rc::Rc;

/// RelPart is an internal relationship of the sheet and the part it
/// targets.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RelPart {
    pub rid: String,
    pub part: String,
}

/// parts_dir is Sheet::parts_dir for the sheet part named part.
pub(crate) fn parts_dir(part: &str) -> (String, &'static str) {
    let d = path::dir(part);
    if d == "/" {
        return ("/".into(), "");
    }
    (path::dir(&d), "../")
}

impl Sheet {
    /// RelParts returns the sheet's internal relationships whose type is
    /// relType (ctypes.Is), in order, with their target parts (a target that
    /// does not resolve is left out). The error is the relationships part
    /// failing to parse.
    pub fn rel_parts(&self, rel_type: &str) -> std::result::Result<Vec<RelPart>, gostd::Error> {
        self.rel_parts_where(|t| ctypes::is(t, rel_type))
    }

    /// RelTypeSuffix returns the sheet's internal relationships whose type
    /// ends with suffix ("/threadedComment": a type the ctypes table does not
    /// list), as RelParts does.
    pub fn rel_type_suffix(&self, suffix: &str) -> std::result::Result<Vec<RelPart>, gostd::Error> {
        self.rel_parts_where(|t| t.ends_with(suffix))
    }

    /// partsDir is the directory beside the sheet's own (the sheet's
    /// /xl/worksheets/sheet1.xml gives /xl), where Excel keeps comments
    /// parts, and the relative target prefix that reaches it from the sheet
    /// ("../"; "" for a sheet at the package root).
    pub(crate) fn parts_dir(&self) -> (String, &'static str) {
        parts_dir(&self.part_name())
    }

    /// AddCommentsPart adds a comments part holding text beside the sheet's
    /// directory, named as Excel names them (commentsN.xml, the first free
    /// N), with its content type override and the sheet's comments
    /// relationship, and returns the part and the relationship id.
    pub fn add_comments_part(
        &self,
        text: &str,
    ) -> std::result::Result<(String, String), gostd::Error> {
        let (dir, prefix) = self.parts_dir();
        let (n, part) = first_free(&self.w.pkg, |n| {
            path::join(&[&dir, &format!("comments{n}.xml")])
        });
        self.w
            .add_part(&part, text.as_bytes(), ctypes::CT_SPREADSHEETML_COMMENTS)?;
        let rid = self.add_rel(ctypes::REL_COMMENTS, &format!("{prefix}comments{n}.xml"))?;
        Ok((part, rid))
    }

    /// AddVMLPart adds a VML drawing holding text in the drawings directory
    /// beside the sheet's (drawings/vmlDrawingN.vml, the first free N), with
    /// the sheet's vmlDrawing relationship, and returns the part and the
    /// relationship id. The part's content type is the package's Default
    /// for the vml extension when it has one (as Excel writes it), else an
    /// override.
    pub fn add_vml_part(&self, text: &str) -> std::result::Result<(String, String), gostd::Error> {
        let (dir, prefix) = self.parts_dir();
        let (n, part) = first_free(&self.w.pkg, |n| {
            path::join(&[&dir, "drawings", &format!("vmlDrawing{n}.vml")])
        });
        self.w
            .add_part(&part, text.as_bytes(), ctypes::CT_VML_DRAWING)?;
        let rid = self.add_rel(
            ctypes::REL_VML_DRAWING,
            &format!("{prefix}drawings/vmlDrawing{n}.vml"),
        )?;
        Ok((part, rid))
    }

    /// addRel adds an internal relationship of relType to target (relative
    /// to the sheet) to the sheet's relationships, creating the part when
    /// the sheet has none, declared in the write set.
    pub(crate) fn add_rel(
        &self,
        rel_type: &str,
        target: &str,
    ) -> std::result::Result<String, gostd::Error> {
        self.declare_rels()?.add(rel_type, target, false)
    }

    /// declareRels returns the sheet's relationships, declared in the write
    /// set before a relationship is added to them. When the sheet has no
    /// relationships part yet (the first Add creates it), the content types
    /// are declared too and the part is recorded in newRels, so that Finish
    /// drops it when the plan leaves it empty (dropEmptyNewRels).
    pub(crate) fn declare_rels(&self) -> std::result::Result<Rc<opc::Rels>, gostd::Error> {
        let part = self.part_name();
        let rels = self.w.pkg.rels(&part)?;
        let name = rels.name();
        self.w.core.declare_part(&name);
        if !self.w.pkg.has(&name) {
            self.w.core.declare_part(opc::CONTENT_TYPES_NAME);
            self.w.new_rels.borrow_mut().insert(name, part);
        }
        Ok(rels)
    }

    /// DropRelPart removes the sheet's relationship rid and the part it
    /// targets (with its content type override). The relationships part
    /// stays, even when it is left empty: opc keeps a sheet's relationships
    /// as one object for the whole plan, so a part deleted here could not
    /// take a later op's relationship.
    pub fn drop_rel_part(&self, rid: &str, part: &str) -> std::result::Result<(), gostd::Error> {
        self.note_table_drop(rid, part);
        self.remove_rel(rid)?;
        if self.w.pkg.has(part) {
            return self.w.delete_part(part);
        }
        Ok(())
    }
}

impl Workspace {
    /// PartsOfType returns the parts of the package whose content type is
    /// ct, in package order.
    pub fn parts_of_type(&self, ct: &str) -> std::result::Result<Vec<String>, gostd::Error> {
        let types = self.pkg.content_types()?;
        let mut names = self.pkg.names();
        names.retain(|name| types.lookup(name).is_some_and(|t| t == ct));
        Ok(names)
    }
}

impl Sheet {
    /// rel_parts_where returns the sheet's internal relationships whose
    /// type wanted takes, in order, with their target parts (a target that
    /// does not resolve is left out).
    fn rel_parts_where(&self, wanted: impl Fn(&str) -> bool) -> gostd::Result<Vec<RelPart>> {
        let rels = self.w.pkg.rels(&self.part_name())?;
        Ok(rels
            .all()
            .into_iter()
            .filter(|r| !r.external() && wanted(&r.type_))
            .filter_map(|r| {
                rels.target_part(&r)
                    .ok()
                    .map(|part| RelPart { rid: r.id, part })
            })
            .collect())
    }
}
