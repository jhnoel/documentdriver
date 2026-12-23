use crate::*;
use gostd::Result;
use std::io::Write;
use std::rc::Rc;

/// Sealed is a package's bytes as a save writes them, built once in
/// memory: every modified XML part serialised and checked for
/// well-formedness, recompressed, and the zip assembled (untouched members
/// copied as their raw entries). A caller reads the bytes (its checks and
/// its result) and then writes those same bytes with CommitSealed, so what
/// it checked is what is saved.
#[derive(Clone, Default)]
pub struct Sealed {
    pub(crate) data: Rc<Vec<u8>>,
    pub(crate) changed: bool,
}

impl Sealed {
    /// Bytes returns the sealed package.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// shared is bytes as a value to keep (for OpenShared), without a copy.
    pub fn shared(&self) -> Rc<Vec<u8>> {
        self.data.clone()
    }

    /// Changed reports whether the sealed package differs from the file the
    /// package was opened from.
    pub fn changed(&self) -> bool {
        self.changed
    }
}

impl Package {
    /// Seal serialises the package as it stands into memory, with the checks
    /// Save makes before it writes (every modified XML part well formed). With
    /// no changes the bytes are the original file's.
    pub fn seal(&self) -> Result<Sealed> {
        self.seal_(true)
    }

    /// SealUnchecked is Seal without the well-formedness check of the modified
    /// XML parts, for a caller that parses every changed part of the sealed
    /// bytes itself and refuses one that is not well formed (the docx commit
    /// gate), so that each part is tokenised once.
    pub fn seal_unchecked(&self) -> Result<Sealed> {
        self.seal_(false)
    }

    /// seal seals the package, checking modified XML parts only when check is true.
    pub(crate) fn seal_(&self, check: bool) -> Result<Sealed> {
        if self.info.borrow().is_none() {
            return Err(err_in_memory());
        }
        let changes = self.collect(check)?;
        // The size is of a file already open, so it is no larger than that.
        let size = self.zr.borrow().size() as usize;
        if !changes.any {
            let mut buf = Vec::with_capacity(size);
            self.copy_all(&self.zr.borrow(), &mut buf)?;
            return Ok(Sealed {
                data: Rc::new(buf),
                changed: false,
            });
        }
        // The sealed package is about the original's size: one buffer that
        // size, not a doubling series of copies of it.
        let mut buf = Vec::with_capacity(size + (64 << 10));
        self.write_changes(&mut buf, &changes)?;
        Ok(Sealed {
            data: Rc::new(buf),
            changed: true,
        })
    }

    /// CommitSealed writes s, sealed from p, to dst ("" or the package's own
    /// file: in place), atomically as Save and SaveAs do, and closes the
    /// package. In place, an unchanged package writes nothing, and a file
    /// someone else modified since it was opened is refused with
    /// ErrChangedOnDisk. The package must not have changed since s was
    /// sealed. A nil error means the bytes are on disk; any error means the
    /// target is untouched.
    pub fn commit_sealed(&self, s: &Sealed, dst: &str) -> Result<()> {
        if self.info.borrow().is_none() {
            return Err(err_in_memory());
        }
        let mut dst = dst;
        let unchanged = || self.check_unchanged_on_disk();
        let mut before: Option<&dyn Fn() -> Result<()>> = None;
        if dst.is_empty() || same_path(&self.path, dst)? {
            if !s.changed {
                return Ok(());
            }
            self.check_unchanged_on_disk()?;
            dst = &self.path;
            before = Some(&unchanged);
        }
        let mut fill = |w: &mut dyn Write| Ok(w.write_all(&s.data)?);
        atomic_write(dst, &self.path, self.perm(), &mut fill, before)
    }

    /// DropContents releases every part's cached content (original string,
    /// tree, replacement bytes, patch) and the parsed content types and
    /// relationships, for a caller that has sealed the package and now only
    /// checks the sealed bytes and commits them (CommitSealed needs nothing
    /// else): a large part's original is not held beside the sealed bytes and
    /// the checks of them. After it the package must only be committed or
    /// closed; reading or editing a part again is an error.
    pub fn drop_contents(&self) {
        for m in self.members.borrow().iter() {
            m.orig.take();
            m.decoded.take();
            m.doc.set(None);
            m.data.take();
            m.patch.take();
            m.dropped.set(true);
        }
        self.ct.take();
        self.rels.take();
    }
}
