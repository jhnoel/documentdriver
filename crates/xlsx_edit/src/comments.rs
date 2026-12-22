use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RelPart is an internal relationship of the sheet and the part it
/// targets.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RelPart {
    pub rid: String,
    pub part: String,
}

impl Sheet {
    /// RelParts returns the sheet's internal relationships whose type is
    /// relType (ctypes.Is), in order, with their target parts (a target that
    /// does not resolve is left out). The error is the relationships part
    /// failing to parse.
    pub fn rel_parts(&self, rel_type: &str) -> std::result::Result<Vec<RelPart>, gostd::Error> {
        todo!()
    }

    /// RelTypeSuffix returns the sheet's internal relationships whose type
    /// ends with suffix ("/threadedComment": a type the ctypes table does not
    /// list), as RelParts does.
    pub fn rel_type_suffix(&self, suffix: &str) -> std::result::Result<Vec<RelPart>, gostd::Error> {
        todo!()
    }

    /// partsDir is the directory beside the sheet's own (the sheet's
    /// /xl/worksheets/sheet1.xml gives /xl), where Excel keeps comments
    /// parts, and the relative target prefix that reaches it from the sheet
    /// ("../"; "" for a sheet at the package root).
    pub(crate) fn parts_dir(&self) -> (String, String) {
        todo!()
    }

    /// AddCommentsPart adds a comments part holding text beside the sheet's
    /// directory, named as Excel names them (commentsN.xml, the first free
    /// N), with its content type override and the sheet's comments
    /// relationship, and returns the part and the relationship id.
    pub fn add_comments_part(&self, text: &str) -> std::result::Result<(String, String), gostd::Error> {
        todo!()
    }

    /// AddVMLPart adds a VML drawing holding text in the drawings directory
    /// beside the sheet's (drawings/vmlDrawingN.vml, the first free N), with
    /// the sheet's vmlDrawing relationship, and returns the part and the
    /// relationship id. The part's content type is the package's Default
    /// for the vml extension when it has one (as Excel writes it), else an
    /// override.
    pub fn add_vml_part(&self, text: &str) -> std::result::Result<(String, String), gostd::Error> {
        todo!()
    }

    /// addRel adds an internal relationship of relType to target (relative
    /// to the sheet) to the sheet's relationships, creating the part when
    /// the sheet has none, declared in the write set.
    pub(crate) fn add_rel(&self, rel_type: &str, target: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// declareRels returns the sheet's relationships, declared in the write
    /// set before a relationship is added to them. When the sheet has no
    /// relationships part yet (the first Add creates it), the content types
    /// are declared too and the part is recorded in newRels, so that Finish
    /// drops it when the plan leaves it empty (dropEmptyNewRels).
    pub(crate) fn declare_rels(&self) -> std::result::Result<Rc<opc::Rels>, gostd::Error> {
        todo!()
    }

    /// DropRelPart removes the sheet's relationship rid and the part it
    /// targets (with its content type override). The relationships part
    /// stays, even when it is left empty: opc keeps a sheet's relationships
    /// as one object for the whole plan, so a part deleted here could not
    /// take a later op's relationship.
    pub fn drop_rel_part(&self, rid: &str, part: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl Workspace {
    /// PartsOfType returns the parts of the package whose content type is
    /// ct, in package order.
    pub fn parts_of_type(&self, ct: &str) -> std::result::Result<Vec<String>, gostd::Error> {
        todo!()
    }
}
