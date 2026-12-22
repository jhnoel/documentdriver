use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ZipStamp is the modification time of every member BuildZip writes:
/// 1980-01-01, the zip format's earliest, so a built package is the same
/// bytes every time.
// PORT: the Go variable ZipStamp (zip.go:13); use a LazyLock or thread_local if building it per call costs.
pub fn zip_stamp() -> gostd::time::Time {
    todo!()
}

/// ZipMember is one member of a zip BuildZip writes: its name in the zip
/// (no leading slash) and its content.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ZipMember {
    pub name: String,
    pub body: String,
}

/// BuildZip returns the bytes of a new zip holding members in order, each
/// deflated and stamped ZipStamp: a template package or a test fixture.
/// It is the one zip writer outside the package's own Save (archtest
/// TestZipThroughOPC).
pub fn build_zip(members: &[ZipMember]) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}
