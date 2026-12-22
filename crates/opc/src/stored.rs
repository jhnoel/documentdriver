use crate::*;
use gostd::Result;
use gostd::flate::{err_eof, err_unexpected_eof};
use gostd::zip::{File, RawData};
use std::borrow::Cow;
use std::rc::Rc;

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
    pub fn same_stored(&self, other: &Package, name: &str) -> Result<bool> {
        let (Some(a), Some(b)) = (self.stored_member(name), other.stored_member(name)) else {
            return Ok(false);
        };
        if a.method != b.method
            || a.crc32 != b.crc32
            || a.compressed_size64 != b.compressed_size64
            || a.uncompressed_size64 != b.uncompressed_size64
        {
            return Ok(false);
        }
        same_raw(&a, &b).map_err(|e| gostd::errorf!(wrap e; "opc: {name}: {e}"))
    }

    /// storedMember returns the zip entry of part name when the part is an
    /// original member whose content is still the stored one, or nil.
    pub(crate) fn stored_member(&self, name: &str) -> Option<Rc<File>> {
        let m = self
            .member(name)
            .filter(|m| !m.deleted.get() && !m.replaced.get())?;
        if m.patch.borrow().is_some() || m.doc.get().is_some_and(|d| d.modified()) {
            return None;
        }
        m.zf.clone()
    }
}

/// sameRaw reports whether two zip entries of equal compressed size hold
/// the same compressed bytes, comparing them in chunks as they stream.
fn same_raw(a: &File, b: &File) -> Result<bool> {
    const CHUNK: usize = 32 << 10;
    let (ra, rb) = (a.raw()?, b.raw()?);
    let mut at = 0u64;
    let mut left = a.compressed_size64;
    while left > 0 {
        let n = left.min(CHUNK as u64) as usize;
        if chunk(&ra, at, n)? != chunk(&rb, at, n)? {
            return Ok(false);
        }
        at += n as u64;
        left -= n as u64;
    }
    Ok(true)
}

/// chunk returns the n bytes of raw at at, or the end-of-file error a read
/// of them gives when the archive ends first.
fn chunk<'a>(raw: &'a RawData<'_>, at: u64, n: usize) -> Result<Cow<'a, [u8]>> {
    let b = raw.at(at, n)?;
    match b.len() {
        k if k == n => Ok(b),
        0 => Err(err_eof()),
        _ => Err(err_unexpected_eof()),
    }
}
