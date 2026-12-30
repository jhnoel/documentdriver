use crate::*;
use gostd::errors::{self, path_error};
use gostd::flate::{self, DEFAULT_COMPRESSION};
use gostd::hash::{Crc32, crc32};
use gostd::zip::{DEFLATE, File, FileHeader, STORE, Writer};
use gostd::{Error, Result, path, strings};
use ooxml_ctypes as ctypes;
use ooxml_splice::Patch;
use std::fs;
use std::io::{self, Write};
use std::rc::Rc;

gostd::sentinel! {
    /// ErrChangedOnDisk is returned by Save when the file was modified by
    /// someone else after the package was opened.
    pub fn err_changed_on_disk = "opc: file changed on disk since it was opened"
}

/// Changes are the members of a package, each with what to write in its
/// place when its bytes changed.
pub(crate) struct Changes {
    pub(crate) members: Vec<(Rc<Member>, Option<Payload>)>,
    /// Anything changed, a deletion included.
    pub(crate) any: bool,
}

impl Package {
    /// pending collects the members whose bytes changed and checks that every
    /// changed XML part is well formed. It reports whether anything changed.
    pub(crate) fn pending(&self) -> Result<Changes> {
        self.collect(true)
    }

    /// collect is pending, checking the changed XML parts only when check is
    /// set. A patched part is checked by its patch (splice.Patch.Check: one
    /// scan of the original), never materialised.
    pub(crate) fn collect(&self, check: bool) -> Result<Changes> {
        let members = self.members.borrow().clone();
        let mut out = Changes {
            members: Vec::with_capacity(members.len()),
            any: false,
        };
        for m in members {
            if m.deleted.get() {
                out.any |= m.zf.is_some();
                out.members.push((m, None));
                continue;
            }
            let change = m.changed()?;
            if let Some(b) = &change {
                out.any = true;
                if check && self.is_xml(&m.name) {
                    let well_formed = match b {
                        Payload::Patch(p) => p.check(),
                        Payload::Data(b) => ooxml_tree::check(b),
                    };
                    well_formed.map_err(|e| gostd::errorf!(wrap e; "opc: {} is not well formed after editing: {e}", m.name))?;
                }
            }
            out.members.push((m, change));
        }
        Ok(out)
    }

    /// IsXML reports whether a part holds XML, by content type or extension.
    pub fn is_xml(&self, name: &str) -> bool {
        if matches!(strings::to_lower(extension(name)).as_str(), "xml" | "rels") {
            return true;
        }
        let Some(t) = self.content_types().ok().and_then(|ct| ct.lookup(name)) else {
            return false;
        };
        let t = strings::to_lower(&t);
        let t = t.split(';').next().unwrap_or_default();
        t == ctypes::CT_APPLICATION_XML || t == "text/xml" || t.ends_with("+xml")
    }

    /// Check re-tokenises every modified XML part and reports the first that is
    /// not well formed.
    pub fn check(&self) -> Result<()> {
        self.pending().map(drop)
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
    pub fn save(&self) -> Result<()> {
        if self.save_in_place()? {
            return self.reopen();
        }
        Ok(())
    }

    /// SaveAndClose saves like Save and then closes the package instead of
    /// reopening it. A nil error means the changes, if any, are on disk; a
    /// non-nil error means the file on disk is unchanged. Nothing that can fail
    /// runs after the rename, so the two cannot be confused.
    pub fn save_and_close(&self) -> Result<()> {
        let saved = self.save_in_place();
        // Closing cannot undo a save, so its failure is not one.
        drop(self.close());
        saved.map(drop)
    }

    /// saveInPlace writes the changes over the original file. It reports
    /// whether it wrote anything.
    pub(crate) fn save_in_place(&self) -> Result<bool> {
        if self.info.borrow().is_none() {
            return Err(err_in_memory());
        }
        let changes = self.pending()?;
        if !changes.any {
            return Ok(false);
        }
        self.check_unchanged_on_disk()?;
        self.write(&self.path, &changes, true)?;
        Ok(true)
    }

    /// SaveAs writes the package to dst. With no changes the original file's
    /// bytes are copied verbatim.
    pub fn save_as(&self, dst: &str) -> Result<()> {
        if self.info.borrow().is_none() {
            return Err(err_in_memory());
        }
        if same_path(&self.path, dst)? {
            return self.save();
        }
        let changes = self.pending()?;
        if !changes.any {
            let zr = self.zr.borrow().clone();
            return self.write_to(dst, false, &|w| self.copy_all(&zr, w));
        }
        self.write(dst, &changes, false)
    }

    /// copy_all writes the bytes of the package's file, as they are, to w.
    /// It fails when the file no longer holds as many as when it was opened.
    pub(crate) fn copy_all(&self, zr: &gostd::zip::Reader, w: &mut dyn Write) -> Result<()> {
        if zr.copy_to(w)? < zr.size() {
            return Err(err_changed_on_disk());
        }
        Ok(())
    }
}

/// stat returns the metadata of the file at path.
fn stat(path: &str) -> Result<fs::Metadata> {
    fs::metadata(gostd::os::path(path)).map_err(|e| path_error("stat", path, e))
}

/// same_file reports whether two paths, with their metadata, are one file.
#[cfg(unix)]
fn same_file((_, a): (&str, &fs::Metadata), (_, b): (&str, &fs::Metadata)) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.dev() == b.dev() && a.ino() == b.ino()
}

/// same_file reports whether two paths, with their metadata, are one file.
/// std has no stable file identity here, so it goes by the resolved paths.
#[cfg(not(unix))]
fn same_file((a, _): (&str, &fs::Metadata), (b, _): (&str, &fs::Metadata)) -> bool {
    matches!((fs::canonicalize(gostd::os::path(a)), fs::canonicalize(gostd::os::path(b))), (Ok(a), Ok(b)) if a == b)
}

/// perm_of returns the permission bits of a file.
#[cfg(unix)]
fn perm_of(info: &fs::Metadata) -> u32 {
    std::os::unix::fs::PermissionsExt::mode(&info.permissions()) & 0o777
}

/// perm_of returns the permission bits of a file, which here say only
/// whether it can be written.
#[cfg(not(unix))]
fn perm_of(info: &fs::Metadata) -> u32 {
    if info.permissions().readonly() {
        0o444
    } else {
        0o666
    }
}

/// chmod does nothing: files have no permissions in WASI.
#[cfg(target_os = "wasi")]
fn chmod(_: &fs::File, _: u32) -> io::Result<()> {
    Ok(())
}

/// chmod sets the permission bits of an open file.
#[cfg(not(target_os = "wasi"))]
fn chmod(f: &fs::File, perm: u32) -> io::Result<()> {
    #[cfg(unix)]
    let p = std::os::unix::fs::PermissionsExt::from_mode(perm);
    #[cfg(not(unix))]
    let p = {
        let mut p = f.metadata()?.permissions();
        p.set_readonly(perm & 0o200 == 0);
        p
    };
    f.set_permissions(p)
}

/// samePath reports whether paths a and b name the same file, or false when b is absent.
pub(crate) fn same_path(a: &str, b: &str) -> Result<bool> {
    let ai = stat(a)?;
    match fs::metadata(gostd::os::path(b)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(path_error("stat", b, e)),
        Ok(bi) => Ok(same_file((a, &ai), (b, &bi))),
    }
}

impl Package {
    /// perm returns the permission bits of the package's file.
    pub(crate) fn perm(&self) -> u32 {
        self.info.borrow().as_ref().map_or(0o600, perm_of)
    }

    /// checkUnchangedOnDisk returns ErrChangedOnDisk when the package's file changed since opening.
    pub(crate) fn check_unchanged_on_disk(&self) -> Result<()> {
        let info = stat(&self.path)?;
        let same = self.info.borrow().as_ref().is_some_and(|was| {
            same_file((&self.path, &info), (&self.path, was))
                && info.len() == was.len()
                && info.modified().ok() == was.modified().ok()
        });
        if same {
            Ok(())
        } else {
            Err(err_changed_on_disk())
        }
    }

    /// reopen reopens the package's file, replacing the package, or returns ErrReopen on failure.
    pub(crate) fn reopen(&self) -> Result<()> {
        let c = open_file(&self.path, self.limits)
            .map_err(|e| gostd::errorf!(wrap err_reopen(), e; "{}: {e}", err_reopen()))?;
        self.replace(c);
        Ok(())
    }

    /// write builds the new zip into dst atomically, the package's own file
    /// when in_place.
    pub(crate) fn write(&self, dst: &str, changes: &Changes, in_place: bool) -> Result<()> {
        self.write_to(dst, in_place, &|w| self.write_changes(w, changes))
    }

    /// write_to writes what fill gives into dst atomically, and hashes it on
    /// the way when hash_saves asked for that. In place, the file must still be
    /// the one opened when the new one takes its place.
    fn write_to(
        &self,
        dst: &str,
        in_place: bool,
        fill: &dyn Fn(&mut dyn Write) -> Result<()>,
    ) -> Result<()> {
        self.saved.set(None);
        let mut fill = |w: &mut dyn Write| {
            if !self.hash_saves.get() {
                return fill(w);
            }
            let mut tee = Tee {
                w,
                hash: gostd::hash::Sha256::new(),
            };
            fill(&mut tee)?;
            self.saved.set(Some(tee.hash.sum()));
            Ok(())
        };
        let before = || self.check_unchanged_on_disk();
        let before: Option<&dyn Fn() -> Result<()>> = if in_place { Some(&before) } else { None };
        atomic_write(dst, &self.path, self.perm(), &mut fill, before)
    }

    /// hash_saves makes the saves from now on hash the file they write, for
    /// saved_digest.
    pub fn hash_saves(&self) {
        self.hash_saves.set(true);
    }

    /// saved_digest is the SHA-256 of the file the last save wrote; None
    /// when it wrote none, or before hash_saves.
    pub fn saved_digest(&self) -> Option<[u8; 32]> {
        self.saved.get()
    }

    /// WriteZip writes the package as it stands (its pending changes included)
    /// to w as a zip, as Save would write it, without touching any file:
    /// untouched members are copied as their original raw entries (the same
    /// compressed bytes, CRC and header, never decompressed), so a damaged
    /// member nothing read stays as it was and fails nothing. It is how a
    /// caller reads the working copy through a reader that opens zips.
    pub fn write_zip(&self, w: &mut dyn Write) -> Result<()> {
        self.write_changes(w, &self.pending()?)
    }

    /// writeChanges writes the zip of the members with changes applied. Every
    /// save goes through it, so it is where one the package's own limits would
    /// not let be read back is refused (check_save, Limits::check_ratio).
    pub(crate) fn write_changes(&self, w: &mut dyn Write, changes: &Changes) -> Result<()> {
        self.check_save(changes)?;
        let zr = self.zr.borrow().clone();
        let mut zw = Writer::new(w);
        // Original members in zip order (directory entries included), then
        // added parts. The members of the zip are in its order.
        let mut members = changes.members.iter().peekable();
        for zf in &zr.file {
            match members.next_if(|(m, _)| m.zf.as_ref().is_some_and(|f| Rc::ptr_eq(f, zf))) {
                None => copy_member(&mut zw, &zr, zf).map_err(|e| {
                    if e.find::<PartError>().is_some() || e.is(&err_changed_on_disk()) {
                        return e;
                    }
                    gostd::errorf!(wrap e; "opc: copying {}: {e}", member_name(&zf.name))
                })?,
                Some((m, _)) if m.deleted.get() => {}
                Some((m, change)) => self.put(&mut zw, m, change.as_ref())?,
            }
        }
        for (m, change) in members.filter(|(m, _)| !m.deleted.get()) {
            self.put(&mut zw, m, change.as_ref())?;
        }
        zw.set_comment(zr.comment.clone())?;
        zw.close()
    }

    /// put writes member m to zw: what change says, else its entry as it is.
    fn put(&self, zw: &mut ZipWriter, m: &Member, change: Option<&Payload>) -> Result<()> {
        let written = match (change, &m.zf) {
            (Some(Payload::Patch(p)), _) => write_patch(zw, self.header_for(m), p, self.limits),
            (Some(Payload::Data(b)), _) => write_member(zw, self.header_for(m), b, self.limits),
            // The input's own member is damaged: say which part.
            (None, Some(zf)) => {
                return copy_member(zw, &self.zr.borrow(), zf).map_err(|err| {
                    if err.find::<PartError>().is_some() || err.is(&err_changed_on_disk()) {
                        return err;
                    }
                    Error::of(PartError {
                        name: m.name.clone(),
                        err,
                    })
                });
            }
            (None, None) => Ok(()), // an added member always has a change
        };
        written.map_err(|e| {
            if e.is(&err_limit()) {
                return part_error(&m.name, e);
            }
            gostd::errorf!(wrap e; "opc: writing {}: {e}", m.name)
        })
    }
}

/// Tee hashes what w takes.
struct Tee<'a> {
    w: &'a mut dyn Write,
    hash: gostd::hash::Sha256,
}

impl Write for Tee<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.w.write(b)?;
        self.hash.write(&b[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.w.flush()
    }
}

/// WriteFile writes data to dst atomically, as a save does: through a
/// temporary file beside dst, synced and renamed over it with mode perm,
/// so dst is either the whole of data or untouched; a dst writes_into names
/// takes the bytes itself. A file already at dst takes away the permissions
/// it does not have, so a private file stays private. A failure is a
/// *WriteError for dst.
pub fn write_file(dst: &str, data: &[u8], perm: u32) -> Result<()> {
    let perm = match fs::metadata(gostd::os::path(dst)) {
        Ok(old) if old.is_file() => perm & perm_of(&old),
        _ => perm,
    };
    atomic_write(dst, "", perm, &mut |w| Ok(w.write_all(data)?), None)
}

/// writes_into reports whether a save to path writes into what is there
/// instead of replacing it: a device, a named pipe or a socket, which path
/// names itself or through links. What was written cannot be read back.
pub fn writes_into(path: &str) -> bool {
    fs::metadata(gostd::os::path(path)).is_ok_and(|m| !m.is_file() && !m.is_dir())
}

/// write_into writes data into the device or pipe at.dst names.
fn write_into(at: &FaultScope, data: &[u8]) -> Result<()> {
    fault(at, STAGE_CREATE, "")?;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .open(gostd::os::path(&at.dst))
        .map_err(|e| path_error("open", &at.dst, e))?;
    fault(at, STAGE_WRITE, "")?;
    f.write_all(data)
        .map_err(|e| path_error("write", &at.dst, e))
}

/// atomicWrite writes a temporary file next to dst, syncs it and renames it
/// over dst. The temporary file is removed on failure. Each stage passes
/// through fault, which tests use to inject failures; src is the path the
/// package was opened from, so that a hook scoped to it sees its saves to
/// other files (snapshots) too. Any failure is a *WriteError for dst,
/// except one of fill's own that no write to the file caused (a damaged
/// member, a part that does not serialise), which is returned as it is.
/// A device or a pipe (writes_into) is never replaced: it gets the bytes
/// once fill has given all of them.
/// before is called directly before the rename, and its failure, which stops
/// the save, is returned as it is too.
pub(crate) fn atomic_write(
    dst: &str,
    src: &str,
    perm: u32,
    fill: &mut dyn FnMut(&mut dyn Write) -> Result<()>,
    before: Option<&dyn Fn() -> Result<()>>,
) -> Result<()> {
    let fail = |err: Error| {
        Error::of(WriteError {
            path: dst.into(),
            err,
        })
    };
    let at = FaultScope {
        dst: dst.into(),
        src: src.into(),
    };
    if writes_into(dst) {
        let mut data = Vec::new();
        fill(&mut data)?;
        return write_into(&at, &data).map_err(fail);
    }
    let (dir, base) = path::split(dst);
    let dir = if dir.is_empty() { "." } else { dir };
    fault(&at, STAGE_CREATE, "").map_err(fail)?;
    let mut tmp = TempFile::create(dir, base).map_err(fail)?;
    let mut out = FaultWriter {
        w: &tmp.file,
        name: &tmp.name,
        at: &at,
        err: None,
    };
    if let Err(e) = fill(&mut out) {
        // io::Error carried only the text of the write's failure through
        // fill: the chain gets the failure itself back.
        return Err(match out.err {
            Some(cause) => fail(errors::wrapping(e.to_string(), vec![e, cause])),
            None => e,
        });
    }
    let step = |stage: &str, op: &str, run: &dyn Fn(&fs::File) -> io::Result<()>| {
        fault(&at, stage, &tmp.name)?;
        run(&tmp.file).map_err(|e| path_error(op, &tmp.name, e))
    };
    step(STAGE_CHMOD, "chmod", &|f| chmod(f, perm)).map_err(fail)?;
    step(STAGE_SYNC, "sync", &|f| f.sync_all()).map_err(fail)?;
    fault(&at, STAGE_CLOSE, &tmp.name).map_err(fail)?;
    fault(&at, STAGE_RENAME, &tmp.name).map_err(fail)?;
    if let Some(before) = before {
        before()?;
    }
    rename(&tmp.name, dst).map_err(fail)?;
    tmp.renamed = true;
    // The file is in place: nothing after this point may report failure.
    if fault(&at, STAGE_DIR_SYNC, dst).is_ok() {
        // Best effort: persist the rename.
        drop(fs::File::open(gostd::os::path(dir)).and_then(|d| d.sync_all()));
    }
    Ok(())
}

/// TempFile is the temporary file of a save, removed when dropped unless
/// it was renamed.
struct TempFile {
    file: fs::File,
    name: String,
    renamed: bool,
}

impl TempFile {
    /// create makes a new file beside base in dir (Go's `os.CreateTemp`):
    /// only its owner can use it, and its name is random.
    fn create(dir: &str, base: &str) -> Result<TempFile> {
        let sep = if dir.ends_with('/') { "" } else { "/" };
        let mut tries = 0;
        loop {
            let mut r = [0; 4];
            gostd::rand::fill(&mut r)?;
            let name = format!("{dir}{sep}.{base}.{}.tmp", u32::from_le_bytes(r));
            let mut o = fs::OpenOptions::new();
            o.read(true).write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            match o.open(gostd::os::path(&name)) {
                Ok(file) => {
                    return Ok(TempFile {
                        file,
                        name,
                        renamed: false,
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && tries < 10_000 => tries += 1,
                Err(e) => return Err(path_error("open", &name, e)),
            }
        }
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.renamed {
            // Already failing: best effort.
            drop(fs::remove_file(gostd::os::path(&self.name)));
        }
    }
}

/// rename moves the file at old over the one at new, which must not be a
/// directory.
fn rename(old: &str, new: &str) -> Result<()> {
    let moved = if fs::symlink_metadata(gostd::os::path(new)).is_ok_and(|m| m.is_dir()) {
        Err(io::Error::new(io::ErrorKind::AlreadyExists, "file exists"))
    } else {
        fs::rename(gostd::os::path(old), gostd::os::path(new))
    };
    moved.map_err(|err| {
        Error::of(LinkError {
            old: old.into(),
            new: new.into(),
            err,
        })
    })
}

/// ZipWriter writes the zip of a save.
type ZipWriter<'a> = Writer<&'a mut dyn Write>;

impl Package {
    /// headerFor returns the zip header for a modified or added member. A
    /// modified member keeps its original header (name, method, timestamps,
    /// attributes, extra fields other than zip64); an added member copies the
    /// header of [Content_Types].xml, so it matches what the producing
    /// application wrote.
    pub(crate) fn header_for(&self, m: &Member) -> FileHeader {
        let mut fh;
        if let Some(zf) = &m.zf {
            fh = zf.header.clone();
        } else {
            fh = FileHeader {
                method: DEFLATE,
                ..Default::default()
            };
            if let Some(ct) = self.member(CONTENT_TYPES_NAME).and_then(|ct| ct.zf.clone()) {
                fh = FileHeader {
                    comment: Vec::new(),
                    extra: Vec::new(),
                    ..ct.header.clone()
                };
            }
            let name = m.name.strip_prefix('/').unwrap_or(&m.name);
            fh.name = name.as_bytes().to_vec();
            if !name.is_ascii() {
                fh.flags |= 0x800;
            }
        }
        fh.extra = strip_zip64(&fh.extra);
        fh
    }
}

/// writeMember compresses data with the header's method and writes it with
/// sizes and CRC in the local header (no data descriptor). A ratio past l is
/// refused.
fn write_member(zw: &mut ZipWriter, mut fh: FileHeader, data: &[u8], l: Limits) -> Result<()> {
    let deflated;
    let body = match fh.method {
        STORE => data,
        DEFLATE => {
            deflated = flate::deflate(data, DEFAULT_COMPRESSION)?;
            &deflated
        }
        method => gostd::bail!("unsupported compression method {method}"),
    };
    fh.flags &= !0x8;
    fh.crc32 = crc32(data);
    fh.compressed_size64 = body.len() as u64;
    fh.uncompressed_size64 = data.len() as u64;
    l.check_ratio(fh.uncompressed_size64, fh.compressed_size64)?;
    zw.create_raw(fh)?;
    Ok(zw.write_all(body)?)
}

/// writePatch is writeMember of a patch's result, streamed: the result is
/// never held whole, and neither is its compressed form. A first pass
/// compresses into a counter for the CRC and the compressed size the
/// local header needs; the second compresses again into the zip. Deflate
/// is deterministic, so both passes make the same bytes, and the entry is
/// byte for byte the one writeMember writes for the same content. Memory
/// over time: the second pass costs a compression, not a copy of the
/// member.
fn write_patch(zw: &mut ZipWriter, mut fh: FileHeader, p: &Patch, l: Limits) -> Result<()> {
    let method = fh.method;
    let size = p.len() as u64;
    let mut compressed = size;
    let crc = match method {
        STORE => {
            let mut sum = Tally {
                w: io::sink(),
                n: 0,
                crc: Crc32::new(),
            };
            p.write_to(&mut sum)?;
            sum.crc.sum()
        }
        DEFLATE => {
            let (crc, n) = deflate_to(&mut io::sink(), p)?;
            compressed = n;
            crc
        }
        _ => gostd::bail!("unsupported compression method {method}"),
    };
    fh.flags &= !0x8;
    fh.uncompressed_size64 = size;
    fh.compressed_size64 = compressed;
    fh.crc32 = crc;
    l.check_ratio(size, compressed)?;
    zw.create_raw(fh)?;
    if method == STORE {
        return p.write_to(zw).map(drop);
    }
    let (_, n) = deflate_to(zw, p)?;
    if n != compressed {
        gostd::bail!("deflate gave {compressed} bytes, then {n}");
    }
    Ok(())
}

/// deflateTo writes p's result deflated, as writeMember compresses, to w,
/// and returns the checksum of the uncompressed bytes and how many
/// compressed ones it wrote.
fn deflate_to(w: &mut dyn Write, p: &Patch) -> Result<(u32, u64)> {
    let out = Tally {
        w,
        n: 0,
        crc: Crc32::new(),
    };
    let mut sum = Tally {
        w: flate::Writer::new(out, DEFAULT_COMPRESSION)?,
        n: 0,
        crc: Crc32::new(),
    };
    p.write_to(&mut sum)?;
    sum.w.close()?;
    Ok((sum.crc.sum(), sum.w.into_inner().n))
}

/// Tally writes to w, counting and summing what it writes.
struct Tally<W> {
    w: W,
    n: u64,
    crc: Crc32,
}

impl<W: Write> Write for Tally<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.w.write_all(b)?;
        self.n += b.len() as u64;
        self.crc.write(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.w.flush()
    }
}

/// copyMember copies an untouched member's compressed bytes. It uses
/// zip.Writer.Copy, except when the central header carries a zip64 extra
/// field, which the writer would duplicate; then the same raw copy is done
/// with that field removed. A member, a folder's entry too, whose local
/// header is damaged or whose data the archive does not hold whole is a
/// *PartError: its copy would declare bytes that are not there, and the
/// package could not be opened again. One the archive of zr no longer holds,
/// because its file was shortened, is ErrChangedOnDisk.
fn copy_member(zw: &mut ZipWriter, zr: &gostd::zip::Reader, zf: &File) -> Result<()> {
    let damaged = |err| {
        Error::of(PartError {
            name: format!("/{}", member_name(&zf.name)),
            err,
        })
    };
    let raw = match zf.raw() {
        Err(_) if zr.is_shortened() => return Err(err_changed_on_disk()),
        raw => raw.map_err(damaged)?,
    };
    if !raw.is_whole() {
        return Err(damaged(gostd::zip::err_format()));
    }
    zw.create_raw(FileHeader {
        extra: strip_zip64(&zf.extra),
        ..zf.header.clone()
    })?;
    if raw.copy_to(zw)? < zf.compressed_size64 {
        return Err(err_changed_on_disk());
    }
    Ok(())
}

/// stripZip64 returns extra without zip64 extended-information fields
/// (header id 0x0001); the writer adds its own when sizes require it.
pub(crate) fn strip_zip64(extra: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(extra.len());
    let mut rest = extra;
    let mut found = false;
    while let [i0, i1, n0, n1, body @ ..] = rest {
        let size = usize::from(u16::from_le_bytes([*n0, *n1]));
        if size > body.len() {
            break;
        }
        let (field, tail) = rest.split_at(4 + size);
        if u16::from_le_bytes([*i0, *i1]) == 0x0001 {
            found = true;
        } else {
            out.extend_from_slice(field);
        }
        rest = tail;
    }
    // A field cut short stays. Fewer bytes than a field's header stay only
    // when no field was left out.
    if !found || rest.len() >= 4 {
        out.extend_from_slice(rest);
    }
    out
}
