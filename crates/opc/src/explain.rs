use crate::*;
use gostd::errors::{PathError, io_text};
use gostd::zip::{err_algorithm, err_format};
use gostd::{Error, ErrorValue, Result};
use ooxml_tree::{Document, Node, SyntaxError};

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
    pub err: Error,
}

impl ErrorValue for OpenError {
    fn message(&self) -> String {
        format!("opc: {}: {}", self.name, self.err)
    }
    fn unwrap_errors(&self) -> Vec<Error> {
        vec![self.err.clone()]
    }
    fn explain(&self) -> Option<String> {
        let why = if self.compound {
            "the file is not a zip package but an OLE compound file: a legacy binary Office file, or an encrypted or password-protected one"
        } else if self.err.is(&err_format()) {
            "the file is not a zip package"
        } else if self.err.is(&err_algorithm()) {
            "the package uses a zip compression method other than stored or deflated"
        } else {
            "the file cannot be opened as a zip package"
        };
        Some(why.to_string())
    }
}

/// compoundMagic starts every OLE compound file ([MS-CFB] 2.2).
pub(crate) static COMPOUND_MAGIC: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// isCompound reports whether r starts with the OLE compound file
/// signature.
pub(crate) fn is_compound(r: &[u8]) -> bool {
    r.starts_with(COMPOUND_MAGIC)
}

/// LimitError is a safety limit tripping (it matches ErrLimit with
/// errors.Is). Error keeps the Go form; Explain says which limit, for a
/// reader of the contract's errors.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LimitError {
    /// What says which limit tripped and by how much.
    pub what: String,
}

impl ErrorValue for LimitError {
    fn message(&self) -> String {
        format!("{}: {}", err_limit(), self.what)
    }
    fn is_target(&self, target: &Error) -> bool {
        target.same(&err_limit())
    }
    fn explain(&self) -> Option<String> {
        Some(format!("the package exceeds a safety limit: {}", self.what))
    }
}

/// limitf returns a LimitError saying what tripped.
pub(crate) fn limitf(msg: impl Into<String>) -> LimitError {
    LimitError { what: msg.into() }
}

/// PartError is a part that cannot be read: its zip member cannot be
/// decompressed, reading it trips a safety limit (Err is a *LimitError),
/// its XML is not well formed (Err is a *tree.SyntaxError), or it is a
/// relationships part with another root (Err is a *RelsRootError). Error
/// keeps the Go form ("opc: <part>: <cause>"); Explain says what is wrong
/// in words for a reader of the contract's errors.
#[derive(Clone, Debug)]
pub struct PartError {
    /// Name is the part name, with its leading slash.
    pub name: String,
    /// Err is the cause.
    pub err: Error,
}

impl ErrorValue for PartError {
    fn message(&self) -> String {
        format!("opc: {}: {}", self.name, self.err)
    }
    fn unwrap_errors(&self) -> Vec<Error> {
        vec![self.err.clone()]
    }
    fn explain(&self) -> Option<String> {
        let name = self.name.strip_prefix('/').unwrap_or(&self.name);
        let syntax = self.err.with_as(|se: &SyntaxError| {
            format!(
                "{name} is not well-formed XML (line {}: {})",
                se.line, se.msg
            )
        });
        let limit = || {
            self.err
                .with_as(|le: &LimitError| le.explain().unwrap_or_default())
        };
        Some(match syntax {
            Some(s) => s,
            None => match limit() {
                Some(why) => format!("{name} cannot be read: {why}"),
                None if self.err.with_as(|_: &RelsRootError| ()).is_some() => {
                    format!("{name} {}", self.err)
                }
                None => format!("{name} cannot be read: its zip member is damaged"),
            },
        })
    }
}

/// RelsRootError is a well-formed relationships part whose root element is
/// not Relationships of the package relationships namespace.
#[derive(Clone, Debug)]
pub struct RelsRootError {
    /// Root is the root element's name as written.
    pub root: String,
}

impl ErrorValue for RelsRootError {
    fn message(&self) -> String {
        if self.root.rsplit(':').next() == Some("Relationships") {
            return "has a root outside the namespace of package relationships".into();
        }
        format!("has the root {}, not Relationships", self.root)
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
    pub err: Option<Error>,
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

impl ErrorValue for MainPartError {
    fn message(&self) -> String {
        let why = self.explain().unwrap_or_default();
        match &self.err {
            Some(e) => format!("opc: {why}: {e}"),
            None => format!("opc: {why}"),
        }
    }
    fn unwrap_errors(&self) -> Vec<Error> {
        self.err.iter().cloned().collect()
    }
    fn explain(&self) -> Option<String> {
        let name = self.name.strip_prefix('/').unwrap_or(&self.name);
        let none = format!("the package has no {} part", self.kind);
        if let Some(why) = self
            .err
            .as_ref()
            .and_then(|e| e.with_as(|pe: &PartError| pe.explain()))
        {
            return why;
        }
        Some(if self.several > 1 {
            format!(
                "the package has {} {} relationships; it may have one",
                self.several, self.rel
            )
        } else if name.is_empty() && self.err.is_some() {
            format!("{none}: its relationship names no part")
        } else if name.is_empty() && self.kind == MAIN_DOCUMENT {
            "the package names no main document".to_string()
        } else if name.is_empty() {
            none
        } else if !self.root.is_empty() {
            format!("{name} has no {} root", self.root)
        } else if self.err.as_ref().is_some_and(|e| e.is(&err_no_part())) {
            format!("{none}: its relationship names {name}, which is not in the package")
        } else {
            format!("{none}: {name} cannot be read")
        })
    }
    fn explain_detail(&self) -> Option<String> {
        Some(self.states.clone()).filter(|s| !s.is_empty())
    }
}

impl Package {
    /// MainTree returns the tree of the package's main part called name (a
    /// relationship's target, with its leading slash, as MainPart returns it;
    /// "" when no relationship names one) and checks its root with isRoot. A part that
    /// is missing, cannot be read, is not well formed or whose root isRoot
    /// refuses is a *MainPartError of kind, whose root is root.
    pub fn main_tree(
        &self,
        name: &str,
        kind: &str,
        root: &str,
        is_root: &mut dyn FnMut(Node) -> bool,
    ) -> Result<Document> {
        let fail = |err: Option<Error>| {
            Error::of(MainPartError {
                kind: kind.into(),
                name: name.into(),
                err,
                ..Default::default()
            })
        };
        if name.is_empty() {
            return Err(fail(None));
        }
        if !self.has(name) {
            return Err(fail(Some(err_no_part())));
        }
        let doc = self
            .part(name)
            .and_then(|pt| pt.tree())
            .map_err(|e| fail(Some(e)))?;
        if !doc.root().is_some_and(is_root) {
            return Err(Error::of(self.wrong_root(kind, name, root)));
        }
        Ok(doc)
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
    pub err: Error,
}

impl ErrorValue for WriteError {
    fn message(&self) -> String {
        format!("opc: write {}: {}", self.path, self.err)
    }
    fn unwrap_errors(&self) -> Vec<Error> {
        vec![self.err.clone()]
    }
    fn explain(&self) -> Option<String> {
        Some(format!("cannot write {}: {}", self.path, reason(&self.err)))
    }
}

/// reason is err's innermost file system cause (the errno text of a path,
/// link or syscall error, which name no file), or err's text when it has
/// none.
pub(crate) fn reason(err: &Error) -> String {
    err.with_as(|e: &PathError| io_text(&e.err))
        .or_else(|| err.with_as(|e: &LinkError| io_text(&e.err)))
        .unwrap_or_else(|| err.to_string())
}

/// LinkError is a failed rename (Go's `*os.LinkError`).
pub(crate) struct LinkError {
    pub(crate) old: String,
    pub(crate) new: String,
    /// The cause.
    pub(crate) err: std::io::Error,
}

impl ErrorValue for LinkError {
    fn message(&self) -> String {
        format!("rename {} {}: {}", self.old, self.new, io_text(&self.err))
    }
}
