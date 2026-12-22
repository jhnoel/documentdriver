use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// MainDocument is the kind word of a main part whose format is not
/// named: MainPartError then says the package names no main document.
pub const MAIN_DOCUMENT: &str = "main document";

impl Package {
    /// MainPart returns the name of the package's one main part: the target
    /// of its one internal package relationship of a type in relTypes
    /// (ctypes.RelOfficeDocument, Transitional or Strict, or Visio's
    /// ctypes.RelDocument), which the package must hold. It is the one
    /// resolver of the main part (rule R7, rulings B67 and C-batch3-8), for
    /// the four tools and for Recognise, so recognising a file and opening it
    /// cannot disagree about which part is the main one. kind names the part
    /// in words ("document", "presentation", "workbook", "Visio document", or
    /// MainDocument). Package relationships that cannot be read are Rels'
    /// error; none or several main relationships, a target that names no part
    /// and one the package does not hold are a *MainPartError of kind. An
    /// external relationship names no part and is not counted. Part names
    /// compare without ASCII case (PartKey); the name returned is the one the
    /// relationship gives.
    pub fn main_part(self: &Rc<Self>, kind: &str, rel_types: &[&str]) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// MainPartOf is MainPart over package relationships the caller read
    /// itself: docx reads a relationships part in UTF-16, which Rels does not.
    pub fn main_part_of(self: &Rc<Self>, kind: &str, rels: &[Relationship], rel_types: &[&str]) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}

/// stated is what a main part is, for a reader: its kind word in
/// MainPartError, and the phrase StatesOther gives.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Stated {
    pub(crate) kind: String,
    pub(crate) phrase: String,
}

/// statedForms gives the words for each format of ctypes.FormatOf.
pub(crate) fn stated_forms(format: &str) -> Option<Stated> {
    todo!()
}

impl Package {
    /// StatesOther says, in one clause, which other kind of document the
    /// package states its main part is, when the tool asked for a main part
    /// of kind: "the package states its main part is a spreadsheet workbook
    /// (xlsx)". It is "" when the package states kind, or no format the
    /// generated table knows. It explains a refusal; it never changes one.
    pub fn states_other(self: &Rc<Self>, kind: &str) -> String {
        todo!()
    }

    /// disagreement returns e with what the package states its main part is
    /// instead, when that is another kind than e's (StatesOther).
    pub(crate) fn disagreement(self: &Rc<Self>, e: &MainPartError) -> MainPartError {
        todo!()
    }

    /// WrongRoot is the error for the main part called name, of kind, whose
    /// root element is not root, with what the package states the part is
    /// instead (StatesOther).
    pub fn wrong_root(self: &Rc<Self>, kind: &str, name: &str, root: &str) -> MainPartError {
        todo!()
    }
}

/// UnrecognisedError is a usable package whose format cannot be stated
/// (Recognise): its main part has no readable content type, or one that
/// is not in the generated table. The remedy is to name the format.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnrecognisedError {
    /// Path is the file, as the caller gave it.
    pub path: String,
    /// Why says what is missing or not known.
    pub why: String,
}

impl gostd::ErrorValue for UnrecognisedError {
    fn message(&self) -> String {
        todo!()
    }
    fn explain(&self) -> Option<String> {
        todo!()
    }
}

/// Recognise returns the format ("docx", "pptx", "xlsx" or "vsdx") of the
/// file at path, from what the package states about itself and nothing
/// else: the content type of its one main part (MainPart), looked up in
/// the table generated from Office-authored files (ctypes.FormatOf). It
/// never looks at the file's extension, at part names or at a part's
/// content, and has no fallback. It reads the zip directory and two small
/// parts, under DefaultLimits. A file that is not a package, trips a
/// limit or names no one main part is the error every tool gives for it;
/// a package whose main content type cannot be stated is an
/// *UnrecognisedError; a file that cannot be read is the file system's
/// error.
pub fn recognise(path: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// maxShownType is how many bytes of a content type a message shows.
pub(crate) const MAX_SHOWN_TYPE: i64 = 200;

impl Package {
    /// format is Recognise of the open package, which path names.
    pub(crate) fn format(self: &Rc<Self>, path: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}
