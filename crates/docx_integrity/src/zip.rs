use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// entry is one zip entry; a directory entry has no data. The data is
/// held as a string, the one copy of an entry the checks keep: the
/// parsed parts' views refer into it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Entry {
    pub(crate) name: String,
    pub(crate) data: String,
}

/// archive is a package read once: its entries, whether it is a readable
/// zip at all, and the container faults reading it found, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Archive {
    pub(crate) entries: Vec<Entry>,
    pub(crate) ok: bool,
    pub(crate) faults: Vec<Finding>,
}

/// unzip reads a package's entries within the limits (readEntries), for
/// every check of it to share.
pub(crate) fn unzip(data: &[u8], l: opc::Limits) -> Rc<Archive> {
    todo!()
}

gostd::sentinel! {
    /// errLimit marks an entry whose reading exceeded a limit.
    pub(crate) fn err_limit = "exceeds a safety limit"
}

/// readEntries reads every zip entry within the limits. Container faults
/// are findings, not errors; it returns false when the bytes are not a
/// readable zip archive at all.
pub(crate) fn read_entries(data: &[u8], l: opc::Limits, findings: &Findings) -> Option<Vec<Entry>> {
    todo!()
}

/// entryName decodes an entry name as docxdriver's zip reader does: UTF-8
/// when the entry says so (or the name is ASCII), code page 437 otherwise.
pub(crate) fn entry_name(f: Option<&gostd::zip::File>) -> String {
    todo!()
}

/// cp437 maps bytes 0x80-0xFF of code page 437 to Unicode.
// PORT: the Go variable cp437 (zip.go:122); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn cp437() -> Vec<char> {
    todo!()
}

/// reader decompresses entries within the limits, counting the bytes
/// actually produced and consumed (never the sizes headers declare). It
/// keeps one buffered reader and one decompressor, reset for each entry.
#[derive(Default)]
pub(crate) struct Reader {
    pub(crate) limits: opc::Limits,
    pub(crate) used: i64,
    pub(crate) br: Option<Rc<Box<dyn std::io::Read>>>,
    pub(crate) fr: Option<Box<dyn std::io::Read>>,
}

/// initialCap bounds the buffer allocated up front from an entry's declared
/// size, which is attacker data.
pub(crate) const INITIAL_CAP: i64 = 1048576;

impl Reader {
    /// read decompresses and returns zip entry f within the limits.
    pub(crate) fn read(&mut self, f: &mut gostd::zip::File) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}

/// countingReader counts the compressed bytes the decompressor consumed.
#[derive(Clone, Default)]
pub(crate) struct CountingReader {
    pub(crate) r: Option<Rc<Box<dyn std::io::Read>>>,
    pub(crate) n: i64,
}

impl CountingReader {
    /// Read reads from the counting reader into p.
    pub fn read(&mut self, p: &[u8]) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }

    /// ReadByte reads one byte, counting it on success.
    pub fn read_byte(&mut self) -> std::result::Result<u8, gostd::Error> {
        todo!()
    }
}
