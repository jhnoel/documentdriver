//! Helpers the package's tests share.
use crate::*;
use gostd::zip::{self, FileHeader, Reader, Writer};
use gostd::{Error, ErrorValue, Result};
use std::fs;
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

pub(crate) use crate::testdeck_test::{self as testdeck, temp_dir, temp_file};

pub const SLIDE1: &str = "/ppt/slides/slide1.xml";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

pub fn must_open(path: &str) -> Rc<Package> {
    open(path).unwrap()
}

pub fn open_mem(b: &[u8]) -> Rc<Package> {
    open_bytes(b, Limits::default()).unwrap()
}

pub fn open_limits(path: &str, l: Limits) -> Rc<Package> {
    open_with_limits(path, l).unwrap()
}

/// build_zip of (name, body) pairs.
pub fn zip_of(ms: &[(&str, &str)]) -> Vec<u8> {
    let ms: Vec<_> = ms
        .iter()
        .map(|(n, b)| ZipMember {
            name: n.to_string(),
            body: b.to_string(),
        })
        .collect();
    build_zip(&ms).unwrap()
}

/// A zip of members as Go's zip.Writer.CreateHeader writes them.
pub fn plain_zip(ms: &[(&str, &[u8], u16)]) -> Vec<u8> {
    let mut zw = Writer::new(Vec::new());
    for (name, data, method) in ms {
        zw.create_header(FileHeader {
            name: name.as_bytes().into(),
            method: *method,
            ..Default::default()
        })
        .unwrap();
        zw.write_all(data).unwrap();
    }
    zw.close().unwrap();
    zw.into_inner()
}

/// Adds a member with exactly these header fields and raw data.
pub fn add_raw(
    zw: &mut Writer<Vec<u8>>,
    name: &str,
    method: u16,
    body: &[u8],
    crc: u32,
    size: usize,
) {
    zw.create_raw(FileHeader {
        name: name.into(),
        method,
        crc32: crc,
        compressed_size64: body.len() as u64,
        uncompressed_size64: size as u64,
        ..Default::default()
    })
    .unwrap();
    zw.write_all(body).unwrap();
}

/// The explanation of an error of type T in e's chain.
#[track_caller]
pub fn explained<T: ErrorValue + 'static>(e: &Error) -> String {
    match e.with_as(|v: &T| v.explain()) {
        Some(Some(s)) => s,
        _ => panic!("{e}: not the error wanted"),
    }
}

/// Parses every XML part of p, checks that serialising the untouched tree
/// gives the stored bytes, and counts them.
pub fn round_trip_all(p: &Package) -> usize {
    let mut n = 0;
    for name in p.names() {
        if !p.is_xml(&name) {
            continue;
        }
        let pt = p.part(&name).unwrap();
        let orig = pt.original().unwrap();
        assert_eq!(
            pt.tree().unwrap().bytes(),
            orig,
            "{name}: serialisation differs"
        );
        n += 1;
    }
    n
}

/// Sets x on the slide's first shape's a:off and returns the old value.
pub fn set_off(p: &Package, part: &str, val: &str) -> String {
    let root = p.part(part).unwrap().tree().unwrap().root().unwrap();
    let of_shape = |n: &ooxml_tree::Node| n.parent().unwrap().parent().unwrap().local() == "spPr";
    let off = root
        .find_all(NS_A, "off")
        .into_iter()
        .find(of_shape)
        .expect("no shape a:off");
    let old = off.attr("x").unwrap().into_owned();
    off.set_attr("x", val).unwrap();
    old
}

/// A file's bytes and modification time.
pub struct Snapshot {
    pub data: Vec<u8>,
    mtime: SystemTime,
}

pub fn snap(path: &str) -> Snapshot {
    Snapshot {
        data: fs::read(path).unwrap(),
        mtime: fs::metadata(path).unwrap().modified().unwrap(),
    }
}

/// Sets the file's modification time into the past, so any rewrite shows.
pub fn age_file(path: &str) {
    let old = SystemTime::now() - Duration::from_secs(48 * 3600);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(old)
        .unwrap();
}

pub fn dir_entries(dir: &str) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect()
}

#[track_caller]
pub fn assert_untouched(path: &str, s: &Snapshot) {
    let now = snap(path);
    assert!(now.data == s.data, "file bytes changed");
    assert_eq!(now.mtime, s.mtime, "file mtime changed");
    let (dir, base) = gostd::path::split(path);
    assert_eq!(dir_entries(dir), [base], "stray files");
}

/// Fails the stage of every save of this thread until dropped.
pub struct Fault(pub Rc<dyn Fn()>);

impl Drop for Fault {
    fn drop(&mut self) {
        (self.0)();
    }
}

pub fn fail_at(stage: &str) -> Fault {
    Fault(set_fault_hook(fail_hook(stage)))
}

/// What set_fault_hook takes.
type Hook = Rc<dyn Fn(&str, &str) -> Result<()>>;

/// A hook that fails one stage.
pub fn fail_hook(stage: &str) -> Hook {
    let stage = stage.to_string();
    Rc::new(move |st, _| {
        if st == stage {
            Err(gostd::errorf!("injected at {st}"))
        } else {
            Ok(())
        }
    })
}

/// A zip member as stored: central header, compressed bytes, and local
/// header bytes (None if not located).
#[derive(Debug, PartialEq)]
pub struct RawEntry {
    pub hdr: FileHeader,
    pub raw: Vec<u8>,
    pub local: Option<Vec<u8>>,
}

impl RawEntry {
    pub fn name(&self) -> String {
        self.hdr.name_str().into_owned()
    }
    /// Everything but the local header, which Go does not compare.
    pub fn stored(&self) -> (&FileHeader, &[u8]) {
        (&self.hdr, &self.raw)
    }
}

pub fn raw_entries(path: &str) -> (Vec<RawEntry>, Vec<u8>) {
    let file = Rc::new(fs::read(path).unwrap());
    let zr = Reader::new(file.clone()).unwrap();
    let mut locals = local_headers(&file).unwrap_or_default().into_iter();
    let raw = |f: &Rc<zip::File>| RawEntry {
        hdr: f.header.clone(),
        raw: f.open_raw().unwrap().into(),
        local: locals.next(),
    };
    (zr.file.iter().map(raw).collect(), zr.comment.clone())
}

/// The local header of each central directory record, in its order.
fn local_headers(file: &[u8]) -> Option<Vec<Vec<u8>>> {
    let u16_at = |i: usize| {
        Some(usize::from(u16::from_le_bytes(
            file.get(i..i + 2)?.try_into().ok()?,
        )))
    };
    let u32_at = |i: usize| Some(u32::from_le_bytes(file.get(i..i + 4)?.try_into().ok()?) as usize);
    let eocd = file.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let (n, mut off) = (u16_at(eocd + 10)?, u32_at(eocd + 16)?);
    let mut out = Vec::new();
    for _ in 0..n {
        if file.get(off..off + 4)? != b"PK\x01\x02" {
            return None;
        }
        let lo = u32_at(off + 42)?;
        out.push(
            file.get(lo..lo + 30 + u16_at(lo + 26)? + u16_at(lo + 28)?)?
                .to_vec(),
        );
        off += 46 + u16_at(off + 28)? + u16_at(off + 30)? + u16_at(off + 32)?;
    }
    Some(out)
}

pub fn index(b: &[u8], sub: &[u8]) -> usize {
    b.windows(sub.len())
        .position(|w| w == sub)
        .expect("not found")
}
