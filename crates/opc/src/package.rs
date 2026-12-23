use crate::*;
use gostd::errors::path_error;
use gostd::{Error, Result, strings, zip};
use ooxml_splice::{Patch, Text};
use ooxml_tree::Document;
use ooxml_xmlscan::{declare_utf8, decode_utf16, is_utf16, utf16_size};
use std::any::Any;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Read, Write};
use std::ops::Deref;
use std::rc::{Rc, Weak};

/// ContentTypesName is the part name of the content types stream.
pub const CONTENT_TYPES_NAME: &str = "/[Content_Types].xml";

gostd::sentinel! {
    /// ErrNoPart is returned when a part does not exist.
    pub fn err_no_part = "opc: no such part"
}

/// Package is an open OPC package. Members are read from the zip file only
/// when asked for, and parsed into trees only on demand. Edits stay in memory
/// until Save.
pub struct Package {
    /// me is the package itself, for the parts and relationships it hands
    /// out.
    me: Weak<Package>,
    pub(crate) path: String,
    /// info is the file's when the package was opened, None for a package
    /// held in memory.
    pub(crate) info: RefCell<Option<fs::Metadata>>,
    /// zr reads the zip: from its file, which it keeps open, or from
    /// memory.
    pub(crate) zr: RefCell<Rc<zip::Reader>>,
    /// zip order, then added members
    pub(crate) members: RefCell<Vec<Rc<Member>>>,
    pub(crate) by_name: RefCell<HashMap<String, Rc<Member>>>,
    pub(crate) ct: RefCell<Option<Rc<ContentTypes>>>,
    pub(crate) rels: RefCell<HashMap<String, Rc<RelsState>>>,
    /// limits are the decompression limits; the members share the budget of
    /// bytes read so far.
    pub(crate) limits: Limits,
    /// notes are pre-existing package defects the package was opened
    /// despite (see Notes).
    pub(crate) notes: RefCell<Vec<String>>,
    /// saved is the SHA-256 of the file the last save wrote, kept once
    /// hash_saves was called.
    pub(crate) saved: Cell<Option<[u8; 32]>>,
    pub(crate) hash_saves: Cell<bool>,
    /// names_gone counts what may have taken a part name out of use (see
    /// names_gone).
    pub(crate) names_gone: Cell<u64>,
}

thread_local! {
    /// LIVE counts the packages of this thread that are not freed.
    static LIVE: Cell<usize> = const { Cell::new(0) };
}

/// live_packages returns how many packages opened on this thread are not
/// freed yet, for tests that no cycle of references keeps one.
pub fn live_packages() -> usize {
    LIVE.get()
}

impl Drop for Package {
    fn drop(&mut self) {
        LIVE.set(LIVE.get().saturating_sub(1));
    }
}

/// Contents is what opening a zip gives a package: everything a reopen
/// replaces.
pub(crate) struct Contents {
    pub(crate) info: Option<fs::Metadata>,
    zr: Rc<zip::Reader>,
    members: Vec<Rc<Member>>,
    by_name: HashMap<String, Rc<Member>>,
    notes: Vec<String>,
}

impl Package {
    /// Notes returns the pre-existing defects the package was opened despite,
    /// in the order met: a zip entry whose part name another entry already
    /// has (the first entry is the part; the later one is copied through on
    /// save, untouched), an entry with data under a directory's name (it is
    /// no part, and copied through too), a content types stream whose root is not Types (it
    /// reads as declaring nothing). A defect the tool did not introduce never
    /// stops an edit or a save; only a file that is not a zip, has no main
    /// part or trips a safety limit is refused.
    pub fn notes(&self) -> Vec<String> {
        self.notes.borrow().clone()
    }
}

/// Content is the bytes of a part, shared: text the arena holds for a tree
/// or a patch, a buffer, or a buffer known to be text.
#[derive(Clone)]
pub(crate) enum Content {
    Text(&'static str),
    Bytes(Rc<Vec<u8>>),
    Shared(Rc<String>),
}

impl Default for Content {
    fn default() -> Content {
        Content::Text("")
    }
}

impl Deref for Content {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Content::Text(s) => s.as_bytes(),
            Content::Bytes(b) => b,
            Content::Shared(s) => s.as_bytes(),
        }
    }
}

/// PartText is a part's original content, shared with the package
/// ([`Part::original_shared`]).
#[derive(Clone)]
pub struct PartText(Content);

thread_local! {
    /// The texts keep_text has kept, by length and CRC-32.
    static KEPT: RefCell<HashMap<(usize, u32), &'static str>> = RefCell::default();
}

/// keep_text keeps text, whose CRC-32 is crc, for the life of the process,
/// as a tree's text is. A text kept before is returned again: a run reads
/// the same part from the same file several times.
pub fn keep_text(text: String, crc: u32) -> &'static str {
    KEPT.with_borrow_mut(|kept| match kept.get(&(text.len(), crc)) {
        Some(&s) if s == text => s,
        _ => {
            let s = ooxml_tree::keep(text);
            kept.insert((s.len(), crc), s);
            s
        }
    })
}

impl PartText {
    /// text returns the content as text. Bytes that are not UTF-8 are none:
    /// the error is the one parsing them gives.
    pub fn text(&self) -> Result<&str> {
        match &self.0 {
            Content::Text(s) => Ok(s),
            Content::Shared(s) => Ok(s),
            Content::Bytes(b) => std::str::from_utf8(b).map_err(|_| not_text(b)),
        }
    }
}

/// not_text returns the error parsing b, which is not UTF-8, gives.
fn not_text(b: &[u8]) -> Error {
    ooxml_tree::check(b)
        .err()
        .unwrap_or_else(|| gostd::errors::new("not UTF-8"))
}

/// member is one zip entry, or a part added since the package was opened.
#[derive(Default)]
pub(crate) struct Member {
    /// None for an added member
    pub(crate) zf: Option<Rc<zip::File>>,
    /// part name, with a leading "/"
    pub(crate) name: String,
    /// the package's; reads of zf count against it
    pub(crate) budget: Rc<Budget>,
    /// decompressed original bytes, once read; a parsed tree shares them
    pub(crate) orig: RefCell<Option<Content>>,
    /// decoded is the original's text when orig is UTF-16
    /// (original_shared)
    pub(crate) decoded: RefCell<Option<Content>>,
    /// the original as OriginalString gives it when it is not UTF-8
    masked: Cell<Option<&'static str>>,
    /// held is what the arena holds of the original, for the life of the
    /// process: a new read after Forget, or in a package open_again gave, finds
    /// it there, not in the zip.
    pub(crate) held: Rc<Held>,
    /// counted is set once a read counted the original against the budget
    /// without keeping it (Part::facts, Part::digest): reading it again is
    /// free, as if it had been kept, in the same turn of the budget and,
    /// for a read of the first turn, in every later one (reset_reads).
    counted: Cell<Option<u64>>,
    /// shared_tree makes the member's tree the one held keeps (read_again).
    shared_tree: bool,
    /// parsed on demand
    pub(crate) doc: Cell<Option<Document>>,
    /// replacement bytes (SetBytes, AddPart)
    pub(crate) data: RefCell<Content>,
    pub(crate) replaced: Cell<bool>,
    /// patch, when set, is the part's content: the original with the
    /// patch's replacements (SetPatch). It excludes doc and data.
    pub(crate) patch: RefCell<Option<Rc<Patch>>>,
    pub(crate) deleted: Cell<bool>,
    /// dropped is set by DropContents: the content is gone.
    pub(crate) dropped: Cell<bool>,
}

/// Held is a part's original in the arena, shared by the packages open_again
/// gives.
#[derive(Default)]
pub(crate) struct Held {
    text: Cell<Option<&'static str>>,
    /// The tree of the original, for readers only (Part::original_tree,
    /// Package::read_again).
    tree: Cell<Option<Document>>,
    /// The SHA-256 and length of the original, once asked for.
    digest: Cell<Option<([u8; 32], i64)>>,
    /// What Part::facts derived from the original, and its length.
    facts: RefCell<Option<(usize, Rc<dyn Any>)>>,
}

/// Open opens the package at path with DefaultLimits. Only the zip central
/// directory and the local file headers are read.
pub fn open(path: &str) -> Result<Rc<Package>> {
    open_with_limits(path, Limits::default())
}

/// OpenWithLimits opens the package at path, bounding what reading it may
/// cost by l (zero fields take their DefaultLimits value). Exceeding a
/// limit is an error wrapping ErrLimit, at open or when a part is read.
pub fn open_with_limits(path: &str, l: Limits) -> Result<Rc<Package>> {
    let l = l.with_defaults();
    let c = open_file(path, l)?;
    Ok(Package::from_contents(path, l, c))
}

/// OpenBytes opens a copy of a package held in memory, bounded by l like
/// OpenWithLimits. The package reads like one opened from a file, but it
/// has no file to save to: Save, SaveAs and SaveAndClose return
/// ErrInMemory. OpenShared does not copy.
pub fn open_bytes(b: &[u8], l: Limits) -> Result<Rc<Package>> {
    open_shared(&Rc::new(b.to_vec()), l)
}

/// Input is a file's bytes, as a function that opens a package from them
/// takes them: a buffer it can keep is not copied, other bytes are.
pub trait Input {
    /// shared returns the bytes in a buffer the package keeps.
    fn shared(&self) -> Rc<Vec<u8>>;
}

impl Input for Rc<Vec<u8>> {
    /// shared returns the same buffer.
    fn shared(&self) -> Rc<Vec<u8>> {
        self.clone()
    }
}

impl Input for [u8] {
    /// shared returns a copy.
    fn shared(&self) -> Rc<Vec<u8>> {
        Rc::new(self.to_vec())
    }
}

impl Input for Vec<u8> {
    /// shared returns a copy.
    fn shared(&self) -> Rc<Vec<u8>> {
        self.as_slice().shared()
    }
}

/// OpenShared is OpenBytes without the copy: the package retains b.
pub fn open_shared(b: &Rc<Vec<u8>>, l: Limits) -> Result<Rc<Package>> {
    let l = l.with_defaults();
    let c = open_reader(
        zip::Reader::new(b.clone()),
        is_compound(b),
        None,
        "(in memory)",
        l,
    )?;
    Ok(Package::from_contents("", l, c))
}

/// open_file opens the file at path and reads its zip directory: what the
/// file held when its size was taken, never an endless device.
pub(crate) fn open_file(path: &str, l: Limits) -> Result<Contents> {
    let f = fs::File::open(gostd::os::path(path)).map_err(|e| path_error("open", path, e))?;
    let info = f.metadata().map_err(|e| path_error("stat", path, e))?;
    let mut start = Vec::new();
    if info.len() > 0 {
        // A failed read is the zip reader's to report.
        drop(
            (&f).take(COMPOUND_MAGIC.len() as u64)
                .read_to_end(&mut start),
        );
    }
    let zr = zip::Reader::from_file(f, info.len(), path);
    open_reader(zr, is_compound(&start), Some(info), path, l)
}

gostd::sentinel! {
    /// ErrInMemory is returned when saving a package opened with OpenBytes.
    pub fn err_in_memory = "opc: package opened from memory cannot be saved"
}

/// openReader takes the parts of the package from zr, its zip directory;
/// info describes the file (None for a package held in memory), compound
/// says it is an OLE compound file, and name labels errors.
pub(crate) fn open_reader(
    zr: Result<zip::Reader>,
    compound: bool,
    info: Option<fs::Metadata>,
    name: &str,
    l: Limits,
) -> Result<Contents> {
    let zr = zr.map_err(|err| {
        Error::of(OpenError {
            name: name.into(),
            compound,
            err,
        })
    })?;
    check_entries(&zr, l).map_err(|e| gostd::errorf!(wrap e; "opc: {name}: {e}"))?;
    Ok(Contents::new(
        Rc::new(zr),
        info,
        l,
        &|_| Rc::default(),
        false,
    ))
}

impl Contents {
    /// new returns the parts of zr; held gives what the arena already holds
    /// of the part with a name, and shared_tree says that its trees are too.
    fn new(
        zr: Rc<zip::Reader>,
        info: Option<fs::Metadata>,
        l: Limits,
        held: &dyn Fn(&str) -> Rc<Held>,
        shared_tree: bool,
    ) -> Contents {
        let budget = Rc::new(Budget::new(l));
        let mut members = Vec::with_capacity(zr.file.len());
        let mut by_name = HashMap::with_capacity(zr.file.len());
        let mut notes = Vec::new();
        for zf in &zr.file {
            if zf.is_dir() {
                // Kept on save, not a part.
                if zf.compressed_size64 > 0 {
                    notes.push(format!(
                        "zip entry {} has data but the name of a directory: it is not a part, and a save keeps it",
                        member_name(&zf.name)
                    ));
                }
                continue;
            }
            let name = format!("/{}", member_name(&zf.name));
            let key = part_key(&name);
            if by_name.contains_key(&key) {
                // The first entry wins; this one is not a part, and save
                // copies it through as it is.
                notes.push(format!(
                    "duplicate part name {name}: the first entry is used"
                ));
                continue;
            }
            let held = held(&name);
            let m = Rc::new(Member {
                zf: Some(zf.clone()),
                name,
                budget: budget.clone(),
                held,
                shared_tree,
                ..Default::default()
            });
            by_name.insert(key, m.clone());
            members.push(m);
        }
        Contents {
            info,
            zr,
            members,
            by_name,
            notes,
        }
    }
}

impl Package {
    /// open_again returns a new package over the bytes this one was opened
    /// from, as open_bytes gives: nothing done to this one shows, and its
    /// reads count from zero against the same limits. What this one already
    /// holds of a part's original for the life of the process is shared, so
    /// reading a part again there costs no second copy.
    pub fn open_again(&self) -> Rc<Package> {
        self.again(false)
    }

    /// read_again is open_again for a reader: the packages it gives share
    /// one tree of each part too, so nothing may edit their trees, which
    /// include those of the content types and the relationships.
    pub fn read_again(&self) -> Rc<Package> {
        self.again(true)
    }

    /// again is open_again, with shared trees or not.
    fn again(&self, shared_tree: bool) -> Rc<Package> {
        let held = |name: &str| {
            self.member(name)
                .filter(|m| m.zf.is_some())
                .map(|m| m.held.clone())
                .unwrap_or_default()
        };
        let c = Contents::new(
            self.zr.borrow().clone(),
            None,
            self.limits,
            &held,
            shared_tree,
        );
        Package::from_contents("", self.limits, c)
    }

    /// from_contents returns the package at path ("" for one held in
    /// memory) with contents c, read under the limits l.
    fn from_contents(path: &str, limits: Limits, c: Contents) -> Rc<Package> {
        LIVE.set(LIVE.get() + 1);
        Rc::new_cyclic(|me| Package {
            me: me.clone(),
            path: path.into(),
            info: RefCell::new(c.info),
            zr: RefCell::new(c.zr),
            members: RefCell::new(c.members),
            by_name: RefCell::new(c.by_name),
            ct: RefCell::default(),
            rels: RefCell::default(),
            limits,
            notes: RefCell::new(c.notes),
            saved: Cell::new(None),
            names_gone: Cell::new(0),
            hash_saves: Cell::new(false),
        })
    }

    /// replace gives the package contents c, dropping all it held.
    pub(crate) fn replace(&self, c: Contents) {
        self.info.replace(c.info);
        self.zr.replace(c.zr);
        self.members.replace(c.members);
        self.by_name.replace(c.by_name);
        self.ct.replace(None);
        self.rels.take();
        self.notes.replace(c.notes);
    }

    /// rc returns the package as the shared value it is: every package is
    /// made by from_contents.
    pub(crate) fn rc(&self) -> Rc<Package> {
        match self.me.upgrade() {
            Some(p) => p,
            None => unreachable!("a package is only reached through its Rc"),
        }
    }

    /// member returns the member of the part name, deleted or not.
    pub(crate) fn member(&self, name: &str) -> Option<Rc<Member>> {
        self.by_name.borrow().get(&part_key(name)).cloned()
    }

    /// present returns the member of a part that exists.
    pub(crate) fn present(&self, name: &str) -> Result<Rc<Member>> {
        match self.member(name) {
            Some(m) if !m.deleted.get() => Ok(m),
            _ => Err(gostd::errorf!(wrap err_no_part(); "{}: {name}", err_no_part())),
        }
    }

    /// Close ends the use of the package. Unsaved edits are discarded. The
    /// file itself was closed once it was read.
    pub fn close(&self) -> Result<()> {
        Ok(())
    }

    /// recycle ends the use of the package and takes the nodes of its trees
    /// back (ooxml_tree::Document::recycle, whose rule the caller must keep).
    /// A package still held elsewhere is left alone.
    pub fn recycle(self: Rc<Self>) {
        if Rc::strong_count(&self) > 1 {
            return;
        }
        for m in self.members.borrow().iter() {
            // The package's own nodes are in its content types and its
            // relationships, which end with it here. Those of a caller are
            // the caller's to know, as said above.
            if let Some(doc) = m.doc.take() {
                doc.recycle();
            }
        }
    }

    /// Path returns the file the package was opened from.
    pub fn path(&self) -> String {
        self.path.clone()
    }

    /// Names returns the names of all parts, including [Content_Types].xml and
    /// relationship parts, in zip order followed by added parts.
    pub fn names(&self) -> Vec<String> {
        self.members
            .borrow()
            .iter()
            .filter(|m| !m.deleted.get())
            .map(|m| m.name.clone())
            .collect()
    }

    /// names_from is names from the member at index from on, with the index
    /// to go on from: while names_gone stays the same, the names of the
    /// earlier calls and these are together what names returns.
    pub fn names_from(&self, from: usize) -> (Vec<String>, usize) {
        let members = self.members.borrow();
        let new = members.iter().skip(from).filter(|m| !m.deleted.get());
        (new.map(|m| m.name.clone()).collect(), members.len())
    }

    /// names_gone changes whenever a part is deleted or takes the place of a
    /// deleted one, and whenever a relationship is removed or gets another
    /// target: an index of the names in use is right while it stays.
    pub fn names_gone(&self) -> u64 {
        self.names_gone.get()
    }

    /// name_gone changes names_gone.
    pub(crate) fn name_gone(&self) {
        self.names_gone.set(self.names_gone.get() + 1);
    }
}

/// rooted is name with a leading slash.
pub(crate) fn rooted(name: &str) -> Cow<'_, str> {
    if name.starts_with('/') {
        Cow::Borrowed(name)
    } else {
        Cow::Owned(format!("/{name}"))
    }
}

/// PartKey normalises a part name for lookup and declaration: a leading
/// slash, lower case (part names compare ASCII-case-insensitively).
pub fn part_key(name: &str) -> String {
    strings::to_lower(&rooted(name))
}

impl Package {
    /// Has reports whether the part exists.
    pub fn has(&self, name: &str) -> bool {
        self.member(name).is_some_and(|m| !m.deleted.get())
    }

    /// named returns the name of the part a caller's argument spells, in any
    /// case and with or without the leading slash, as the package holds it.
    /// An argument without a slash or a dot is an address, never a part.
    pub fn named(&self, arg: &str) -> Option<String> {
        let part = self.part(arg).ok().filter(|_| arg.contains(['/', '.']))?;
        Some(part.name())
    }

    /// in_input reports whether the package had the part when it was opened,
    /// deleted since or not. A part added under such a name takes the place
    /// of the input's part.
    pub fn in_input(&self, name: &str) -> bool {
        self.member(name).is_some_and(|m| m.zf.is_some())
    }

    /// Part returns the part with the given name ("/ppt/slides/slide1.xml"; the
    /// leading slash is optional).
    pub fn part(&self, name: &str) -> Result<Rc<Part>> {
        self.present(name).map(|m| self.part_of(m))
    }

    /// AddPart adds a new part with the given bytes. If contentType is not empty
    /// and the content types stream does not already give the part that type
    /// through its extension's Default, an Override is added.
    pub fn add_part(&self, name: &str, data: &[u8], content_type: &str) -> Result<Rc<Part>> {
        let name = &*rooted(name);
        check_part_name(name)?;
        if !content_type.is_empty() {
            // Refused before anything changes: no part is added that the
            // content types stream cannot register.
            self.registers_types()?;
        }
        let old = self.member(name);
        if old.as_ref().is_some_and(|m| !m.deleted.get()) {
            gostd::bail!("opc: part {name} already exists");
        }
        if !content_type.is_empty() {
            let ct = self.content_types()?;
            if ct.default(extension(name)).unwrap_or_default() != content_type {
                ct.set_override(name, content_type)?;
            }
        }
        Ok(self.put_part(name, data, old))
    }

    /// add_parts adds new parts of one content type, as add_part adds each,
    /// and walks the content types stream once for all of them. Nothing is
    /// added when one cannot be.
    pub fn add_parts(&self, parts: &[(String, &[u8])], content_type: &str) -> Result<()> {
        if !content_type.is_empty() {
            self.registers_types()?;
        }
        let mut seen = HashSet::new();
        for (name, _) in parts {
            check_part_name(&rooted(name))?;
            if self.has(name) || !seen.insert(part_key(name)) {
                gostd::bail!("opc: part {name} already exists");
            }
        }
        if !content_type.is_empty() {
            self.content_types()?
                .set_overrides(parts.iter().map(|(name, _)| name.as_str()), content_type)?;
        }
        for (name, data) in parts {
            let name = &*rooted(name);
            self.put_part(name, data, self.member(name));
        }
        Ok(())
    }

    /// put_part adds the part name, whose type is registered, in the place of
    /// old, the deleted member of that name, if there was one.
    fn put_part(&self, name: &str, data: &[u8], old: Option<Rc<Member>>) -> Rc<Part> {
        let data = self.utf8_xml(name, data);
        if let Some(old) = old {
            // Re-adding a deleted part: write it in the old member's place.
            old.deleted.set(false);
            self.name_gone();
            old.replace(data);
            return self.part_of(old);
        }
        let m = Rc::new(Member {
            name: name.into(),
            data: RefCell::new(data),
            replaced: Cell::new(true),
            ..Default::default()
        });
        self.by_name.borrow_mut().insert(part_key(name), m.clone());
        self.members.borrow_mut().push(m.clone());
        self.part_of(m)
    }

    /// utf8XML returns a copy of data, the content of a new or replaced part
    /// called name: in UTF-8 when it is XML in well-formed UTF-16 (a copy of
    /// a part stored so), else as it is.
    fn utf8_xml(&self, name: &str, data: &[u8]) -> Content {
        let text = (is_utf16(data) && self.is_xml(name)).then(|| decode_utf16(data));
        Content::Bytes(Rc::new(match text.flatten() {
            Some(text) => declare_utf8(&text).into_owned().into_bytes(),
            None => data.to_vec(),
        }))
    }

    /// DeletePart removes a part and its content-type Override, if any. It does
    /// not touch relationships that point at the part.
    pub fn delete_part(&self, name: &str) -> Result<()> {
        let m = self.present(name)?;
        if part_key(name) == part_key(CONTENT_TYPES_NAME) {
            gostd::bail!("opc: cannot delete the content types stream");
        }
        self.content_types()?.remove_override(&m.name);
        m.deleted.set(true);
        self.name_gone();
        m.doc.set(None);
        m.patch.take();
        self.rels.borrow_mut().remove(&part_key(&m.name));
        Ok(())
    }

    /// part_of returns member m as a part.
    fn part_of(&self, m: Rc<Member>) -> Rc<Part> {
        Rc::new(Part { pkg: self.rc(), m })
    }
}

/// checkPartName returns an error when name is an invalid part name.
pub(crate) fn check_part_name(name: &str) -> Result<()> {
    if name == "/"
        || name.ends_with('/')
        || ["//", "\\", "/./", "/../"]
            .iter()
            .any(|bad| name.contains(bad))
    {
        gostd::bail!("opc: invalid part name {}", gostd::fmt::q(name));
    }
    Ok(())
}

/// extension returns the extension after the last dot in the final path element.
pub(crate) fn extension(name: &str) -> &str {
    let base = name.rsplit('/').next().unwrap_or_default();
    base.rsplit_once('.').map_or("", |(_, ext)| ext)
}

/// Part is one part of a package.
#[derive(Clone)]
pub struct Part {
    pub(crate) pkg: Rc<Package>,
    pub(crate) m: Rc<Member>,
}

impl Part {
    /// Name returns the part name, with a leading slash.
    pub fn name(&self) -> String {
        self.m.name.clone()
    }

    /// ContentType returns the part's content type from the content types
    /// stream.
    pub fn content_type(&self) -> Result<String> {
        Ok(self
            .pkg
            .content_types()?
            .lookup(&self.m.name)
            .unwrap_or_default()
            .into_owned())
    }
}

impl Member {
    /// original returns the member's original bytes, caching them, or an error after sealing.
    pub(crate) fn original(&self) -> Result<Content> {
        if self.dropped.get() {
            gostd::bail!(
                "opc: {}: the package's contents were dropped after sealing",
                self.name
            );
        }
        if let Some(b) = &*self.orig.borrow() {
            return Ok(b.clone());
        }
        let read = match (self.held.text.get(), &self.zf) {
            (Some(s), _) => self.count(s.len()).map(|()| Content::Text(s)),
            (None, Some(zf)) => self
                .uncounted(|b| b.read(zf))
                .map(|b| Content::Bytes(Rc::new(b))),
            (None, None) => Ok(Content::default()), // an added member has no original
        };
        let b = read.map_err(|err| self.unreadable(err))?;
        self.orig.replace(Some(b.clone()));
        Ok(b)
    }

    /// unreadable is the error of a part that cannot be read because of err.
    fn unreadable(&self, err: Error) -> Error {
        Error::of(PartError {
            name: self.name.clone(),
            err,
        })
    }

    /// pristine reports whether the member's content is its original, not
    /// parsed.
    fn pristine(&self) -> bool {
        let edited =
            self.doc.get().is_some() || self.replaced.get() || self.patch.borrow().is_some();
        self.zf.is_some() && !edited && !self.dropped.get() && !self.deleted.get()
    }

    /// counted_now reports whether the budget has counted the original in
    /// this turn or the first.
    fn counted_now(&self) -> bool {
        let turn = self.budget.turn.get();
        self.counted.get().is_some_and(|t| t == 0 || t == turn)
    }

    /// note_counted records that the budget has counted the original.
    fn note_counted(&self) {
        if !self.counted_now() {
            self.counted.set(Some(self.budget.turn.get()));
        }
    }

    /// uncounted reads the member with read, against a fresh total when the
    /// budget has counted it before.
    fn uncounted<T>(&self, read: impl FnOnce(&Budget) -> Result<T>) -> Result<T> {
        if !self.counted_now() {
            return read(&self.budget);
        }
        let used = self.budget.used.replace(0);
        let res = read(&self.budget);
        self.budget.used.set(used);
        res
    }

    /// count counts the n bytes of the original as read, unless they have
    /// been.
    fn count(&self, n: usize) -> Result<()> {
        if self.counted_now() {
            Ok(())
        } else {
            self.budget.reread(n)
        }
    }

    /// count_once is count for a reader that does not keep the bytes.
    fn count_once(&self, n: usize) -> Result<()> {
        if self.orig.borrow().is_none() {
            self.count(n).map_err(|err| self.unreadable(err))?;
            self.note_counted();
        }
        Ok(())
    }

    /// decode returns the text of the original b, which is UTF-16, in UTF-8,
    /// its declaration then naming UTF-8. The text counts against the limits
    /// like the bytes. Malformed UTF-16 gives None: it is left as it is
    /// stored, which the tree refuses.
    fn decode(&self, b: &[u8]) -> Result<Option<Content>> {
        if let Some(text) = &*self.decoded.borrow() {
            return Ok(Some(text.clone()));
        }
        let Some(n) = utf16_size(b) else {
            return Ok(None);
        };
        self.budget
            .count_text(n)
            .map_err(|err| self.unreadable(err))?;
        let text = decode_utf16(b).unwrap_or_default();
        let text = Content::Shared(Rc::new(declare_utf8(&text).into_owned()));
        self.decoded.replace(Some(text.clone()));
        Ok(Some(text))
    }

    /// original_shared is the text XML is read from: original with a buffer
    /// that is UTF-8 turned into text, without a copy, or what one with a
    /// UTF-16 byte order mark says in UTF-8. Other bytes stay a buffer.
    fn original_shared(&self) -> Result<Content> {
        let b = match self.original()? {
            Content::Bytes(b) => b,
            text => return Ok(text),
        };
        if is_utf16(&b) {
            return Ok(self.decode(&b)?.unwrap_or(Content::Bytes(b)));
        }
        if std::str::from_utf8(&b).is_err() {
            return Ok(Content::Bytes(b));
        }
        self.orig.take(); // so that b is the only owner, and nothing is copied
        let text = Content::Shared(Rc::new(
            String::from_utf8(Rc::unwrap_or_clone(b)).unwrap_or_default(),
        ));
        self.orig.replace(Some(text.clone()));
        Ok(text)
    }

    /// original_text is original_shared as text the arena holds, None when it
    /// is not text.
    pub(crate) fn original_text(&self) -> Result<Option<&'static str>> {
        let s = match self.original_shared()? {
            Content::Text(s) => return Ok(Some(s)),
            Content::Shared(s) => s,
            Content::Bytes(_) => return Ok(None),
        };
        let decoded = self.decoded.take().is_some();
        if !decoded {
            self.orig.take(); // as above
        }
        let text = Rc::unwrap_or_clone(s);
        let text = match &self.zf {
            Some(zf) => keep_text(text, zf.crc32),
            None => ooxml_tree::keep(text),
        };
        if decoded {
            self.decoded.replace(Some(Content::Text(text)));
        } else {
            self.held.text.set(Some(text));
            self.orig.replace(Some(Content::Text(text)));
        }
        Ok(Some(text))
    }

    /// masked_text is the text OriginalString gives for the original b, which
    /// is not UTF-8.
    fn masked_text(&self, b: &[u8]) -> &'static str {
        if let Some(s) = self.masked.get() {
            return s;
        }
        let s = mask(b).leak();
        self.masked.set(Some(s));
        s
    }

    /// replace makes b the member's content, discarding any tree or patch.
    fn replace(&self, b: Content) {
        self.doc.set(None);
        self.patch.take();
        self.data.replace(b);
        self.replaced.set(true);
    }

    /// tree is Part::tree.
    pub(crate) fn tree(&self) -> Result<Document> {
        if let Some(doc) = self.doc.get() {
            return Ok(doc);
        }
        if self.patch.borrow().is_some() {
            return Err(gostd::errorf!(wrap err_spliced(); "{}: {}", err_spliced(), self.name));
        }
        let shared = self.shared_tree && !self.replaced.get();
        let parsed = if self.replaced.get() {
            let data = self.data.borrow().clone();
            ooxml_tree::parse(&data)
        } else {
            let text = self.original_text()?; // read, and counted, in every package
            match (
                self.held.tree.get().filter(|doc| shared && !doc.modified()),
                text,
            ) {
                (Some(doc), _) => Ok(doc),
                (None, Some(s)) => ooxml_tree::parse_string(s), // shares the original's bytes
                (None, None) => ooxml_tree::parse(&self.original()?),
            }
        };
        let doc = parsed.map_err(|err| self.unreadable(err))?;
        if shared {
            self.held.tree.set(Some(doc));
        }
        self.doc.set(Some(doc));
        Ok(doc)
    }

    /// text is Part::text.
    pub(crate) fn text(&self) -> Result<Content> {
        let patched = self.patch.borrow().as_ref().is_some_and(|p| !p.empty());
        let edited = self.doc.get().is_some_and(|d| d.modified()) || self.replaced.get() || patched;
        if self.zf.is_some() && !edited {
            self.original_shared()
        } else {
            self.current()
        }
    }

    /// current returns the member's bytes as they would be saved.
    pub(crate) fn current(&self) -> Result<Content> {
        if let Some(doc) = self.doc.get().filter(|doc| doc.modified()) {
            return Ok(Content::Bytes(Rc::new(doc.bytes())));
        }
        if self.replaced.get() {
            return Ok(self.data.borrow().clone());
        }
        let patch = self.patch.borrow().clone();
        match patch {
            Some(p) if !p.empty() => Ok(Content::Bytes(Rc::new(p.string().into_bytes()))),
            _ => self.original(),
        }
    }
}

/// payload is what a changed member writes: bytes, or a patch streamed
/// over the original (SetPatch), never materialised.
#[derive(Clone)]
pub(crate) enum Payload {
    Data(Content),
    Patch(Rc<Patch>),
}

impl Payload {
    /// size returns the length of what the payload writes.
    pub(crate) fn size(&self) -> u64 {
        match self {
            Payload::Data(b) => b.len() as u64,
            Payload::Patch(p) => p.len() as u64,
        }
    }
}

impl Member {
    /// changed returns what to write when the member's bytes differ from the
    /// original, None when they do not.
    pub(crate) fn changed(&self) -> Result<Option<Payload>> {
        if self.zf.is_none() {
            return self.current().map(|b| Some(Payload::Data(b)));
        }
        let patch = self.patch.borrow().clone();
        if let Some(p) = patch {
            return Ok((!p.empty() && !same_as_original(&p)).then_some(Payload::Patch(p)));
        }
        if !self.replaced.get() && !self.doc.get().is_some_and(|d| d.modified()) {
            return Ok(None);
        }
        let cur = self.current()?;
        let same = *cur == *self.original()? || *cur == *self.original_shared()?;
        Ok((!same).then_some(Payload::Data(cur)))
    }
}

/// sameAsOriginal reports whether a non-empty patch's result is its
/// original all the same (an insertion and a deletion that cancel out),
/// comparing as it streams, without a copy.
pub(crate) fn same_as_original(p: &Patch) -> bool {
    let orig = p.original();
    if p.len() != orig.len() as i64 {
        return false;
    }
    let mut c = CmpWriter {
        want: orig.as_bytes(),
    };
    p.write_to(&mut c).is_ok() && c.want.is_empty()
}

/// cmpWriter compares what is written to it with the bytes it still wants,
/// failing at the first difference.
struct CmpWriter<'a> {
    want: &'a [u8],
}

impl Write for CmpWriter<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.want = self
            .want
            .strip_prefix(b)
            .ok_or_else(|| io::Error::other("differs"))?;
        Ok(b.len())
    }

    /// Does nothing: nothing is held back.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// HashWriter hashes what is written to it.
struct HashWriter(gostd::hash::Sha256);

impl Write for HashWriter {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.write(b);
        Ok(b.len())
    }

    /// Does nothing: nothing is held back.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Part {
    /// Bytes returns the part's current bytes: the serialised tree if it was
    /// parsed, otherwise the replacement or original bytes.
    pub fn bytes(&self) -> Result<Vec<u8>> {
        Ok(self.m.current()?.to_vec())
    }

    /// Text returns the current text of an XML part as bytes: Bytes, or
    /// OriginalString when the part has not changed. Whatever parses a part's
    /// bytes itself takes them from here, since Bytes may be UTF-16.
    pub fn text(&self) -> Result<Vec<u8>> {
        Ok(self.m.text()?.to_vec())
    }

    /// The SHA-256 and the length of the part's current bytes. Those of an
    /// original member are taken once: an image read under several names, or
    /// listed again, is not hashed again. A member that has not been read is
    /// hashed as it is decompressed, and not kept.
    pub fn digest(&self) -> Result<([u8; 32], i64)> {
        let m = &self.m;
        if !m.pristine() {
            let b = m.current()?;
            return Ok((gostd::hash::sha256(&b), b.len() as i64));
        }
        if let Some((sum, n)) = m.held.digest.get() {
            m.count_once(n as usize)?;
            return Ok((sum, n));
        }
        let mut h = HashWriter(gostd::hash::Sha256::new());
        let n = self.write_to(&mut h)?;
        m.note_counted();
        let d = (h.0.sum(), n);
        m.held.digest.set(Some(d));
        Ok(d)
    }

    /// facts returns what derive makes of the part's current bytes. For an
    /// original member that is done once, for this package and those that
    /// open_again and read_again give, and the bytes are not kept; each
    /// package counts them against its limits as if it had read and kept
    /// them. A part has facts of one type.
    pub fn facts<T: 'static>(&self, derive: impl FnOnce(&[u8]) -> T) -> Result<Rc<T>> {
        let m = &self.m;
        if !m.pristine() {
            return Ok(Rc::new(derive(&m.current()?)));
        }
        let held = m.held.facts.borrow().clone();
        if let Some((n, facts)) = held
            && let Ok(facts) = facts.downcast::<T>()
        {
            m.count_once(n)?;
            return Ok(facts);
        }
        let keep = m.orig.borrow().is_some() || m.held.text.get().is_some();
        let b = m.original()?;
        let facts = Rc::new(derive(&b));
        m.held.facts.replace(Some((b.len(), facts.clone())));
        if !keep {
            m.orig.take();
            m.note_counted();
        }
        Ok(facts)
    }

    /// WriteTo writes the part's current bytes to w. An original member
    /// that has not been read, parsed or replaced is decompressed straight
    /// into w within the package's limits, so a large part (an image) is
    /// never held whole; any other part writes its current bytes.
    pub fn write_to(&self, w: &mut dyn std::io::Write) -> Result<i64> {
        let m = &self.m;
        let edited = m.doc.get().is_some() || m.replaced.get() || m.patch.borrow().is_some();
        let unread = m.orig.borrow().is_none() && !m.dropped.get() && !m.deleted.get();
        if let Some(zf) = m.zf.as_ref().filter(|_| !edited && unread) {
            let mut cw = CountingWriter { w, n: 0 };
            m.uncounted(|b| b.stream(zf, &mut cw))
                .map_err(|e| m.unreadable(e))?;
            return Ok(cw.n);
        }
        let b = m.current()?;
        w.write_all(&b)?;
        Ok(b.len() as i64)
    }
}

/// countingWriter counts the bytes written through it to w.
struct CountingWriter<'a> {
    w: &'a mut dyn Write,
    n: i64,
}

impl Write for CountingWriter<'_> {
    fn write(&mut self, p: &[u8]) -> io::Result<usize> {
        let n = self.w.write(p)?;
        self.n += n as i64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.w.flush()
    }
}

/// mask returns b as text of the same length, with U+0001 for every byte
/// that is not UTF-8.
fn mask(b: &[u8]) -> String {
    b.utf8_chunks()
        .map(|c| c.valid().to_string() + &"\u{1}".repeat(c.invalid().len()))
        .collect()
}

impl Part {
    /// Original returns the part's bytes as stored in the file when the package
    /// was opened, a copy that is the caller's. Added parts have none.
    pub fn original(&self) -> Result<Vec<u8>> {
        if self.m.zf.is_none() {
            return Ok(Vec::new());
        }
        Ok(self.m.original()?.to_vec())
    }

    /// OriginalString is the text of Original, an XML part's, without a copy
    /// and held for the life of the process: a part stored in UTF-16 is in
    /// UTF-8 here, and its declaration says so. Tree, SetPatch and every
    /// offset are over this text. None for an added part. A byte that is not
    /// UTF-8 is U+0001 in it: XML allows neither, so reading the text gives
    /// the error, at the offset, that the bytes give.
    pub fn original_string(&self) -> Result<Option<&'static str>> {
        let m = &self.m;
        if m.zf.is_none() {
            return Ok(None);
        }
        if let Some(s) = m.original_text()? {
            return Ok(Some(s));
        }
        Ok(Some(m.masked_text(&m.original()?)))
    }

    /// original_rc is OriginalString, with its errors, as text that is not
    /// held for the life of the process: it is freed once Forget or
    /// DropContents is called and every copy of it is dropped. Text the
    /// arena already holds, because a tree or OriginalString took it, is
    /// given as that.
    pub fn original_rc(&self) -> Result<Option<Text>> {
        let m = &self.m;
        if m.zf.is_none() {
            return Ok(None);
        }
        match m.original_shared()? {
            Content::Text(s) => Ok(Some(Text::Static(s))),
            Content::Shared(s) => {
                let all = 0..s.len();
                Ok(Some(Text::Shared(s, all)))
            }
            Content::Bytes(b) => Ok(Some(Text::Static(m.masked_text(&b)))),
        }
    }

    /// original_shared is OriginalString's text, or the bytes when they are
    /// not text; None for an added part.
    /// Unlike OriginalString, whose text is held for the life of the
    /// process, the bytes go once Forget is called and every PartText of
    /// them is dropped.
    pub fn original_shared(&self) -> Result<Option<PartText>> {
        if self.m.zf.is_none() {
            return Ok(None);
        }
        self.m.original_shared().map(|b| Some(PartText(b)))
    }

    /// original_tree returns the tree of the part's original, for readers:
    /// it is shared with the packages open_again gives, is not the tree tree
    /// returns, and must not be edited. None for an added part. The error of
    /// a part that is not well formed is the bare one parsing it gives.
    pub fn original_tree(&self) -> Result<Option<Document>> {
        let m = &self.m;
        if m.zf.is_none() {
            return Ok(None);
        }
        let Some(s) = m.original_text()? else {
            return Err(not_text(&m.original()?));
        };
        if let Some(doc) = m.held.tree.get().filter(|doc| !doc.modified()) {
            return Ok(Some(doc));
        }
        let doc = ooxml_tree::parse_string(s)?;
        m.held.tree.set(Some(doc));
        Ok(Some(doc))
    }

    /// Tree parses the part on first use and returns its tree. Edits to the tree
    /// are saved with the package.
    pub fn tree(&self) -> Result<Document> {
        self.m.tree()
    }

    /// SetBytes replaces the part's content, discarding any parsed tree or
    /// patch (and the package's cached view of it, for content types and
    /// relationships). XML in UTF-16 is stored in UTF-8, as a part that is
    /// edited is.
    pub fn set_bytes(&self, b: &[u8]) {
        self.m.replace(self.pkg.utf8_xml(&self.m.name, b));
        self.drop_cached();
    }
}

gostd::sentinel! {
    /// ErrSpliced is returned by Tree for a part whose content is a patch:
    /// it is never parsed into a tree.
    pub fn err_spliced = "opc: part is edited as a patch and has no tree"
}

impl Part {
    /// SetPatch makes the part's content the patch p over its original
    /// string: the part is changed when p is not empty, and saving streams
    /// p's WriteTo into the zip writer, so the part's bytes are never held
    /// twice. p must be over the part's original (a patch made from
    /// OriginalString); the caller may keep adding to it until the package
    /// is saved, and a later SetPatch, SetBytes or DeletePart replaces it.
    /// Saving checks it with Check instead of re-tokenising the result. An
    /// added part has no original to patch, and a part already replaced or
    /// whose tree was modified is refused rather than losing those edits; an
    /// unmodified tree is dropped.
    pub fn set_patch(&self, p: &Rc<Patch>) -> Result<()> {
        let m = &self.m;
        if m.zf.is_none() {
            gostd::bail!("opc: {}: an added part has no original to patch", m.name);
        }
        if m.replaced.get() || m.doc.get().is_some_and(|d| d.modified()) {
            gostd::bail!(
                "opc: {}: already changed; a patch would discard the change",
                m.name
            );
        }
        if p.original().as_bytes() != &*m.original_shared()? {
            gostd::bail!("opc: {}: the patch is not over the part's original", m.name);
        }
        m.doc.set(None);
        m.patch.replace(Some(p.clone()));
        self.drop_cached();
        Ok(())
    }

    /// Forget drops the part's cached original bytes, so that a caller that
    /// visits many large parts one at a time (a search over every worksheet)
    /// holds one at a time. The next read decompresses the member again, and
    /// counts against the package's read limits again. It does nothing and
    /// reports false for a part a save or a reader may still need: added,
    /// replaced, patched or deleted, or parsed into a tree (whose nodes share
    /// the bytes; an unmodified tree is not dropped either, since callers may
    /// hold its nodes). Text OriginalString gave stays valid, and is what the
    /// next read finds.
    pub fn forget(&self) -> bool {
        let m = &self.m;
        if m.zf.is_none()
            || m.replaced.get()
            || m.patch.borrow().is_some()
            || m.deleted.get()
            || m.doc.get().is_some()
        {
            return false;
        }
        m.orig.take();
        m.decoded.take();
        m.counted.set(None);
        true
    }

    /// Patch returns the part's patch (SetPatch), or nil.
    pub fn patch(&self) -> Option<Rc<Patch>> {
        self.m.patch.borrow().clone()
    }

    /// dropCached drops the package's parsed view of the part when it is the
    /// content types stream or a relationships part.
    pub(crate) fn drop_cached(&self) {
        let key = part_key(&self.m.name);
        if key == part_key(CONTENT_TYPES_NAME) {
            self.pkg.ct.take();
        }
        self.pkg
            .rels
            .borrow_mut()
            .retain(|_, r| part_key(&r.name) != key);
    }

    /// Modified reports whether the part's bytes differ from the original.
    pub fn modified(&self) -> Result<bool> {
        Ok(self.m.changed()?.is_some())
    }
}

/// The count of decompressed bytes at one time (Package::mark_reads).
#[derive(Clone, Copy)]
pub struct Reads(i64);

impl Package {
    /// MarkReads returns the count of decompressed bytes (the total limit)
    /// as it is now, for reset_reads.
    pub fn mark_reads(&self) -> Reads {
        Reads(self.budget().map_or(0, |b| b.used.get()))
    }

    /// Sets the count back to what it was at mark_reads: a caller that reads
    /// many units of one open package does it before each, so that a unit
    /// costs what it would in a package opened for it alone. Returns the
    /// bytes counted since. What was read stays in memory, so the caller
    /// opens the package again once they add up.
    pub fn reset_reads(&self, to: Reads) -> i64 {
        let Some(b) = self.budget() else { return 0 };
        b.turn.set(b.turn.get() + 1);
        b.used.replace(to.0) - to.0
    }

    /// budget returns what the parts of the zip count against, None when it
    /// has none.
    fn budget(&self) -> Option<Rc<Budget>> {
        let members = self.members.borrow();
        let m = members.iter().find(|m| m.zf.is_some())?;
        Some(m.budget.clone())
    }

    /// Modified reports whether saving would change the file.
    pub fn modified(&self) -> Result<bool> {
        for m in self.members.borrow().iter() {
            if m.deleted.get() {
                if m.zf.is_some() {
                    return Ok(true);
                }
            } else if m.changed()?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// ChangedParts returns the names of the parts whose saved bytes would
    /// differ from the original: modified, added and deleted parts, in zip
    /// order followed by added parts.
    pub fn changed_parts(&self) -> Result<Vec<String>> {
        self.changed_parts_except(None)
    }

    /// ChangedPartsExcept is ChangedParts without the parts skip (when not
    /// nil) reports, which it does not compare. Only a part whose tree was
    /// modified or whose bytes were replaced is serialised and compared, so a
    /// caller that skips the parts it already knew changed (the first
    /// operation to change each, asked after every operation) serialises each
    /// part about once, not once per call.
    pub fn changed_parts_except(
        &self,
        mut skip: Option<&mut dyn FnMut(&str) -> bool>,
    ) -> Result<Vec<String>> {
        let members = self.members.borrow().clone(); // skip may use the package
        let mut out = Vec::new();
        for m in members {
            if skip.as_mut().is_some_and(|skip| skip(&m.name)) {
                continue;
            }
            if if m.deleted.get() {
                m.zf.is_some()
            } else {
                m.changed()?.is_some()
            } {
                out.push(m.name.clone());
            }
        }
        Ok(out)
    }
}
