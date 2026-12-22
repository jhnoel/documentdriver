use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Package {
    /// SameStored reports whether part name is the same stored zip member in p
    /// and in other: in both it is an original member not edited since the
    /// package was opened, with the same compression method, checksum and
    /// sizes in its header and the same compressed bytes. Equal stored forms
    /// are equal contents, so a caller compares a part without decompressing
    /// it, and a member Save copies through compressed (a corrupt one
    /// included) compares equal to its source. Only compressed bytes are
    /// read, never decompressed. false says only that the stored forms differ
    /// or that a side has no such original member; the contents may still be
    /// equal.
    pub fn same_stored(&self, other: &Package, name: &str) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// storedMember returns the zip entry of part name when the part is an
    /// original member whose content is still the stored one, or nil.
    pub(crate) fn stored_member(&self, name: &str) -> Option<Rc<gostd::zip::File>> {
        todo!()
    }
}

/// sameRaw reports whether two zip entries of equal compressed size hold
/// the same compressed bytes, comparing them in chunks as they stream.
pub(crate) fn same_raw(a: &mut gostd::zip::File, b: &mut gostd::zip::File) -> std::result::Result<bool, gostd::Error> {
    todo!()
}
