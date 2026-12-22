use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// diffCommand is the grammar and help of docx diff.
pub(crate) fn diff_command() -> Rc<cli::Command> {
    todo!()
}

/// unchanged counts what a plan, or a diff, left as it was (docs/contract.md,
/// section 4).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct Unchanged {
    #[tag(json = "paragraphs")]
    pub paragraphs: i64,
    #[tag(json = "tables")]
    pub tables: i64,
    #[tag(json = "sections")]
    pub sections: i64,
    #[tag(json = "comments")]
    pub comments: i64,
    #[tag(json = "parts")]
    pub parts: i64,
}

/// partChanges compares two packages part by part: the names of the parts
/// that differ, were added or were removed, in the order of b then a, and
/// the number that are the same. b nil is a and nothing changed. A part
/// stored as the same zip member on both sides is the same without being
/// decompressed, so a corrupt member copied through compares equal; other
/// parts compare by their bytes. A part in listed (keys from opc.PartKey,
/// the parts a plan says it changed) whose bytes cannot be read counts as
/// differing; any other unreadable part is an error.
pub(crate) fn part_changes(a: &[u8], b: &[u8], listed: &std::collections::BTreeMap<String, bool>) -> std::result::Result<(Vec<String>, i64), gostd::Error> {
    todo!()
}

/// samePart reports whether part name of b exists in a with the same
/// bytes: the same stored zip member, or else the same decompressed bytes.
pub(crate) fn same_part(a: &Rc<opc::Package>, b: &Rc<opc::Package>, name: &str) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// checkParts compares the input and the output part by part and counts
/// the identical ones into kept. A part that differs but is not in listed
/// (the parts the plan changed) is a broken promise: the run is refused
/// with internal rather than reported as if nothing else changed.
pub(crate) fn check_parts(input: &[u8], output: &[u8], listed: &[String], kept: &mut Unchanged) -> std::result::Result<(), gostd::Error> {
    todo!()
}

#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct DiffResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "other")]
    pub other: String,
    #[tag(json = "changed")]
    pub changed: Vec<gostd::json::Value>,
    #[tag(json = "deleted")]
    pub deleted: Vec<String>,
    #[tag(json = "parts")]
    pub parts: Vec<String>,
    #[tag(json = "unchanged")]
    pub unchanged: Unchanged,
}

/// openForDiff reads and models one of diff's two documents. A file that
/// does not open is invalid_document in opc's words (cli.Explain), as
/// read and apply give it (rule R7): never the internal error chain or
/// the file's path.
pub(crate) fn open_for_diff(path: &str) -> std::result::Result<(Vec<u8>, Rc<docx_model::Document>), gostd::Error> {
    todo!()
}

/// runDiff compares the two named documents and writes the JSON result.
pub(crate) fn run_diff(p: &cli::Parsed, stdout: &mut dyn std::io::Write, ropt: &docx_read::Options) -> std::result::Result<(), gostd::Error> {
    todo!()
}
