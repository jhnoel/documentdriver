use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrChangedOnDisk is returned by Save when the file was modified by
    /// someone else after the package was opened.
    pub fn err_changed_on_disk = "opc: file changed on disk since it was opened"
}

impl Package {
    /// pending collects the members whose bytes changed and checks that every
    /// changed XML part is well formed. It reports whether anything changed.
    pub(crate) fn pending(self: &Rc<Self>) -> std::result::Result<Option<std::collections::HashMap<Rc<Member>, Payload>>, gostd::Error> {
        todo!()
    }

    /// collect is pending, checking the changed XML parts only when check is
    /// set. A patched part is checked by its patch (splice.Patch.Check: one
    /// scan of the original), never materialised.
    pub(crate) fn collect(self: &Rc<Self>, check: bool) -> std::result::Result<Option<std::collections::HashMap<Rc<Member>, Payload>>, gostd::Error> {
        todo!()
    }

    /// IsXML reports whether a part holds XML, by content type or extension.
    pub fn is_xml(self: &Rc<Self>, name: &str) -> bool {
        todo!()
    }

    /// Check re-tokenises every modified XML part and reports the first that is
    /// not well formed.
    pub fn check(self: &Rc<Self>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

gostd::sentinel! {
    /// ErrReopen wraps a failure to reopen the package after Save renamed the
    /// new file into place. The file on disk holds the saved changes; only the
    /// in-memory package is unusable.
    pub fn err_reopen = "opc: saved, but reopening failed"
}

impl Package {
    /// Save writes the package back to the file it was opened from. If nothing
    /// changed it writes nothing at all. Otherwise it checks every modified XML
    /// part, writes a new zip to a temporary file in the same directory (copying
    /// untouched members' compressed bytes, recompressing only modified ones),
    /// syncs it and renames it over the original. On any error before the
    /// rename the original file is untouched and the temporary file is removed.
    /// After the rename the package is reopened from the new file; if that
    /// fails the error wraps ErrReopen, the file is saved and the package is
    /// closed.
    pub fn save(self: &Rc<Self>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// SaveAndClose saves like Save and then closes the package instead of
    /// reopening it. A nil error means the changes, if any, are on disk; a
    /// non-nil error means the file on disk is unchanged. Nothing that can fail
    /// runs after the rename, so the two cannot be confused.
    pub fn save_and_close(self: &Rc<Self>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// saveInPlace writes the changes over the original file. It reports
    /// whether it wrote anything.
    pub(crate) fn save_in_place(self: &Rc<Self>) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// SaveAs writes the package to dst. With no changes the original file's
    /// bytes are copied verbatim.
    pub fn save_as(self: &Rc<Self>, dst: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// samePath reports whether paths a and b name the same file, or false when b is absent.
pub(crate) fn same_path(a: &str, b: &str) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

impl Package {
    /// checkUnchangedOnDisk returns ErrChangedOnDisk when the package's file changed since opening.
    pub(crate) fn check_unchanged_on_disk(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// reopen reopens the package's file, replacing the package, or returns ErrReopen on failure.
    pub(crate) fn reopen(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// write builds the new zip into dst atomically.
    pub(crate) fn write(&self, dst: &str, changes: &std::collections::HashMap<Rc<Member>, Payload>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// WriteZip writes the package as it stands (its pending changes included)
    /// to w as a zip, as Save would write it, without touching any file:
    /// untouched members are copied as their original raw entries (the same
    /// compressed bytes, CRC and header, never decompressed), so a damaged
    /// member nothing read stays as it was and fails nothing. It is how a
    /// caller reads the working copy through a reader that opens zips.
    pub fn write_zip(self: &Rc<Self>, w: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// writeZip writes the zip of the members with changes applied.
    pub(crate) fn write_zip_(&self, w: &mut dyn std::io::Write, changes: &std::collections::HashMap<Rc<Member>, Payload>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// WriteFile writes data to dst atomically, as a save does: through a
/// temporary file beside dst, synced and renamed over it with mode perm,
/// so dst is either the whole of data or untouched. A failure is a
/// *WriteError for dst.
pub fn write_file(dst: &str, data: &[u8], perm: u32) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// atomicWrite writes a temporary file next to dst, syncs it and renames it
/// over dst. The temporary file is removed on failure. Each stage passes
/// through fault, which tests use to inject failures; src is the path the
/// package was opened from, so that a hook scoped to it sees its saves to
/// other files (snapshots) too. Any failure is a *WriteError for dst,
/// except one of fill's own that no write to the file caused (a damaged
/// member, a part that does not serialise), which is returned as it is.
pub(crate) fn atomic_write(dst: &str, src: &str, perm: u32, fill: &mut dyn FnMut(&mut dyn std::io::Write) -> std::result::Result<(), gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Package {
    /// headerFor returns the zip header for a modified or added member. A
    /// modified member keeps its original header (name, method, timestamps,
    /// attributes, extra fields other than zip64); an added member copies the
    /// header of [Content_Types].xml, so it matches what the producing
    /// application wrote.
    pub(crate) fn header_for(&self, m: &Member) -> gostd::zip::FileHeader {
        todo!()
    }
}

/// writeMember compresses data with the header's method and writes it with
/// sizes and CRC in the local header (no data descriptor).
pub(crate) fn write_member(zw: &mut gostd::zip::Writer<&mut dyn std::io::Write>, fh: &gostd::zip::FileHeader, data: &[u8]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// writePatch is writeMember of a patch's result, streamed: the result is
/// never held whole, and neither is its compressed form. A first pass
/// compresses into a counter for the CRC and the compressed size the
/// local header needs; the second compresses again into the zip. Deflate
/// is deterministic, so both passes make the same bytes, and the entry is
/// byte for byte the one writeMember writes for the same content. Memory
/// over time: the second pass costs a compression, not a copy of the
/// member.
pub(crate) fn write_patch(zw: &mut gostd::zip::Writer<&mut dyn std::io::Write>, fh: &gostd::zip::FileHeader, p: &ooxml_splice::Patch) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// deflateTo writes p's result deflated, as writeMember compresses, to w,
/// summing the uncompressed bytes into crc when it is not nil.
pub(crate) fn deflate_to(w: &mut dyn std::io::Write, p: &ooxml_splice::Patch, crc: &gostd::hash::Crc32) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// countWriter counts the bytes written to it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct CountWriter(pub i64);

impl CountWriter {
    /// Write adds len(b) to the count and reports all bytes written.
    pub fn write(&mut self, b: &[u8]) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}

/// crcWriter writes to w and sums what it writes. It takes only bytes
/// (unlike io.MultiWriter, whose WriteString copies each string whole),
/// so a patch streams the original through a small buffer.
pub(crate) struct CrcWriter {
    pub(crate) crc: gostd::hash::Crc32,
    pub(crate) w: Box<dyn std::io::Write>,
}

impl CrcWriter {
    /// Write adds b to the checksum and writes it to the underlying writer.
    pub fn write(&self, b: &[u8]) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}

/// copyMember copies an untouched member's compressed bytes. It uses
/// zip.Writer.Copy, except when the central header carries a zip64 extra
/// field, which the writer would duplicate; then the same raw copy is done
/// with that field removed.
pub(crate) fn copy_member(zw: &mut gostd::zip::Writer<&mut dyn std::io::Write>, zf: &mut gostd::zip::File) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// stripZip64 returns extra without zip64 extended-information fields
/// (header id 0x0001); the writer adds its own when sizes require it.
pub(crate) fn strip_zip64(extra: &[u8]) -> Vec<u8> {
    todo!()
}

/// writeErrs is a writer that keeps the first error its writes return, so
/// atomicWrite can tell a failure to write the file from a failure of
/// fill itself (a damaged member it copies, a part that does not
/// serialise), which is not a *WriteError.
pub(crate) struct WriteErrs {
    pub(crate) w: Box<dyn std::io::Write>,
    pub(crate) err: Option<gostd::Error>,
}

impl WriteErrs {
    /// Write writes b to the underlying writer and keeps its first error.
    pub fn write(&mut self, b: &[u8]) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}
