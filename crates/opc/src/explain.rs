use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// OpenError is a file that cannot be opened as a zip package at all.
/// Error keeps the Go form ("opc: <name>: <cause>"); Explain says what is
/// wrong in words for a reader of the contract's errors.
#[derive(Clone, Debug)]
pub struct OpenError {
    /// Name labels the package: the path the caller gave, or "(in
    /// memory)".
    pub name: String,
    /// Compound is set when the file is an OLE compound file: a legacy
    /// binary Office file, or an encrypted or password-protected one.
    pub compound: bool,
    /// Err is the zip reader's error.
    pub err: gostd::Error,
}

impl gostd::ErrorValue for OpenError {
    fn message(&self) -> String {
        todo!()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        todo!()
    }
    fn explain(&self) -> Option<String> {
        todo!()
    }
}

/// compoundMagic starts every OLE compound file ([MS-CFB] 2.2).
pub(crate) static COMPOUND_MAGIC: &'static [u8] = &[208, 207, 17, 224, 161, 177, 26, 225];

/// isCompound reports whether r starts with the OLE compound file
/// signature.
pub(crate) fn is_compound(r: &mut dyn std::io::Read) -> bool {
    todo!()
}

/// LimitError is a safety limit tripping (it matches ErrLimit with
/// errors.Is). Error keeps the Go form; Explain says which limit, for a
/// reader of the contract's errors.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LimitError {
    /// What says which limit tripped and by how much.
    pub what: String,
}

impl gostd::ErrorValue for LimitError {
    fn message(&self) -> String {
        todo!()
    }
    fn is_target(&self, target: &gostd::Error) -> bool {
        todo!()
    }
    fn explain(&self) -> Option<String> {
        todo!()
    }
}

/// limitf returns a LimitError whose What is formatted from format and
/// args.
pub(crate) fn limitf(msg: impl Into<String>) -> LimitError {
    todo!()
}

/// PartError is a part that cannot be read: its zip member cannot be
/// decompressed, reading it trips a safety limit (Err is a *LimitError),
/// or its XML is not well formed (Err is a *tree.SyntaxError). Error
/// keeps the Go form ("opc: <part>: <cause>"); Explain says what is wrong
/// in words for a reader of the contract's errors.
#[derive(Clone, Debug, Default)]
pub struct PartError {
    /// Name is the part name, with its leading slash.
    pub name: String,
    /// Err is the cause.
    pub err: Option<gostd::Error>,
}

impl gostd::ErrorValue for PartError {
    fn message(&self) -> String {
        todo!()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        todo!()
    }
    fn explain(&self) -> Option<String> {
        todo!()
    }
}

/// MainPartError is a package without a usable main part (the target of
/// its officeDocument relationship, or Visio's document relationship):
/// no relationship names one, several do, the part it names is not in
/// the package,
/// the part cannot be read or is not well formed, or its root is another
/// element. All four tools give it as invalid_document (rule R7); Explain
/// is its one wording.
#[derive(Clone, Debug, Default)]
pub struct MainPartError {
    /// Kind names the main part in words: "document", "presentation",
    /// "workbook", "Visio document", or MainDocument when no format is
    /// named.
    pub kind: String,
    /// Name is the part name the relationship names, with its leading
    /// slash (the first one's, with Several); "" when no relationship
    /// names a part.
    pub name: String,
    /// Root, when set, is the local name of the root element the part
    /// should have and does not.
    pub root: String,
    /// Err is the cause: ErrNoPart for a part not in the package, a
    /// *PartError for one that cannot be read, the relationship's error
    /// when it names no part (Name is then ""); nil otherwise.
    pub err: Option<gostd::Error>,
    /// Several, when above 1, is how many main relationships of type Rel
    /// the package has, though it may have one (ruling C-batch3-8): no
    /// one of them is the main part.
    pub several: i64,
    /// Rel names the main relationship's type in words, the last segment
    /// of its type ("officeDocument", "document"); used with Several.
    pub rel: String,
    /// States says which other kind of document the package states its
    /// main part is (StatesOther), or "": why the part asked for is not
    /// there.
    pub states: String,
}

impl gostd::ErrorValue for MainPartError {
    fn message(&self) -> String {
        todo!()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        todo!()
    }
    fn explain(&self) -> Option<String> {
        todo!()
    }
    fn explain_detail(&self) -> Option<String> {
        todo!()
    }
}

impl Package {
    /// MainTree returns the tree of the package's main part called name (a
    /// relationship's target, with its leading slash, as MainPart returns it;
    /// "" when no relationship names one) and checks its root with isRoot. A part that
    /// is missing, cannot be read, is not well formed or whose root isRoot
    /// refuses is a *MainPartError of kind, whose root is root.
    pub fn main_tree(self: &Rc<Self>, name: &str, kind: &str, root: &str, is_root: &mut dyn FnMut(Node) -> bool) -> std::result::Result<Option<Document>, gostd::Error> {
        todo!()
    }
}

/// WriteError is a save that could not write its target file: the
/// temporary file beside it could not be created, written, synced or
/// renamed over it. The file at Path is untouched. Error keeps the Go
/// form; Explain names only Path, which the caller gave, and the reason,
/// never the temporary file.
#[derive(Clone, Debug)]
pub struct WriteError {
    /// Path is the file the save was to write.
    pub path: String,
    /// Err is the failure, as the file system or a fault hook gave it.
    pub err: gostd::Error,
}

impl gostd::ErrorValue for WriteError {
    fn message(&self) -> String {
        todo!()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        todo!()
    }
    fn explain(&self) -> Option<String> {
        todo!()
    }
}

/// reason is err's innermost file system cause (the errno text of a path,
/// link or syscall error, which name no file), or err's text when it has
/// none.
pub(crate) fn reason(err: &gostd::Error) -> String {
    todo!()
}
