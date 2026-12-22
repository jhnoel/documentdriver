use std::io::Write as _;
use std::rc::Rc;

use super::*;
use crate::flate::tests::sample;
use crate::{hash, hex};

fn open(b: &[u8]) -> crate::Result<Reader> {
    Reader::new(Rc::new(b.to_vec()))
}

fn error<T>(r: crate::Result<T>) -> String {
    r.err().map_or("no error".into(), |e| e.to_string())
}

/// An archive with an entry of each kind, the last a raw one whose sizes
/// need zip64.
fn archive() -> Vec<u8> {
    let mut o = Vec::new();
    let mut w = Writer::new(&mut o);
    let modified = Some(315532800);
    w.create_header(FileHeader {
        name: b"[Content_Types].xml".into(),
        method: DEFLATE,
        modified,
        ..Default::default()
    })
    .unwrap();
    w.write_all(&sample(5000, 10)).unwrap();
    w.create_header(FileHeader {
        name: "é.bin".into(),
        comment: b"c".into(),
        ..Default::default()
    })
    .unwrap();
    w.write_all(&sample(50, 256)).unwrap();
    w.create_header(FileHeader {
        name: b"dir/".into(),
        modified,
        ..Default::default()
    })
    .unwrap();
    w.create_raw(FileHeader {
        name: b"raw".into(),
        crc32: 7,
        compressed_size64: 3,
        uncompressed_size64: 1 << 32,
        ..Default::default()
    })
    .unwrap();
    w.write_all(b"abc").unwrap();
    w.set_comment("end").unwrap();
    w.close().unwrap();
    assert_eq!(error(w.close()), "zip: writer closed twice");
    drop(w);
    o
}

#[test]
fn writes_as_go() {
    let o = archive();
    // The SHA-256 of Go 1.27.5's archive.
    let want = "ce16d67cd4b9281d5433426bf872ef73cd1bc2927b821ef0cf843b782b0a66fa";
    assert_eq!(
        (o.len(), hex::encode_to_string(&hash::sha256(&o)).as_str()),
        (1577, want)
    );
}

#[test]
fn reads_back() {
    let o = archive();
    let r = open(&o).unwrap();
    assert_eq!(r.comment, b"end");
    let names: Vec<_> = r.file.iter().map(|f| f.name_str()).collect();
    assert_eq!(names, ["[Content_Types].xml", "é.bin", "dir/", "raw"]);
    assert_eq!(r.file[0].read_all().unwrap(), sample(5000, 10));
    assert_eq!((r.file[0].modified_date, r.file[0].modified_time), (33, 0));
    assert_eq!(r.file[1].read_all().unwrap(), sample(50, 256));
    assert_eq!(r.file[2].read_all().unwrap(), b"");
    assert_eq!(r.file[3].uncompressed_size64, 1 << 32);
    assert_eq!(*r.file[3].open_raw().unwrap(), *b"abc");
    assert_eq!(error(r.file[3].read_all()), "unexpected EOF");
}

#[test]
fn copies_members() {
    let r = open(&archive()).unwrap();
    let mut o = Vec::new();
    let mut w = Writer::new(&mut o);
    for f in &r.file[..3] {
        w.copy(f).unwrap();
    }
    w.close().unwrap();
    drop(w);
    let c = open(&o).unwrap();
    for (f, g) in r.file.iter().zip(&c.file) {
        assert_eq!(f.header, g.header);
        assert_eq!(f.read_all().unwrap(), g.read_all().unwrap());
    }
    // Bytes before the archive move its start.
    let moved = [b"junk", &o[..]].concat();
    assert_eq!(
        open(&moved).unwrap().file[1].read_all().unwrap(),
        sample(50, 256)
    );
}

#[test]
fn refuses_damage() {
    let o = archive();
    assert_eq!(error(open(b"")), "zip: not a valid zip file");
    assert_eq!(error(open(&o[..o.len() - 1])), "zip: not a valid zip file");
    // A changed byte of stored data.
    let at = open(&o).unwrap().file[1].data_offset().unwrap() as usize;
    let mut m = o.clone();
    m[at] ^= 1;
    assert_eq!(
        error(open(&m).unwrap().file[1].read_all()),
        "zip: checksum error"
    );
    // No byte changed makes a read panic.
    for i in 0..o.len() {
        for v in [0, 0xff, o[i] ^ 1, o[i] ^ 0x80] {
            let mut m = o.clone();
            m[i] = v;
            if let Ok(r) = open(&m) {
                for f in &r.file {
                    let _ = (f.open_raw().is_ok(), f.read_all().is_ok());
                }
            }
        }
    }
}

#[test]
fn refuses_wrong_use() {
    let mut w = Writer::new(Vec::new());
    assert_eq!(
        w.write(b"x").unwrap_err().to_string(),
        "zip: write to closed file"
    );
    w.create("d/").unwrap();
    assert_eq!(
        w.write(b"x").unwrap_err().to_string(),
        "zip: write to directory"
    );
    assert_eq!(
        error(w.create_header(FileHeader {
            method: 9,
            ..Default::default()
        })),
        "zip: unsupported compression algorithm"
    );
    assert_eq!(
        error(w.set_comment(vec![0; 65536])),
        "zip: Writer.Comment too long"
    );
    assert_eq!(
        error(w.create(&"a".repeat(65536))),
        "zip: FileHeader.Name too long"
    );
}

/// All a reader gives of an archive, or why it gives none.
fn all(r: crate::Result<Reader>) -> Vec<String> {
    let r = match r {
        Ok(r) => r,
        Err(e) => return vec![e.to_string()],
    };
    let mut copy = Vec::new();
    r.copy_to(&mut copy).unwrap();
    let mut out = vec![format!(
        "{} {} {:?}",
        r.size(),
        hash::crc32(&copy),
        r.comment
    )];
    for f in &r.file {
        let pieces = f.raw().and_then(|raw| {
            let mut b = Vec::new();
            raw.copy_to(&mut b).map(|()| b)
        });
        let whole = f.open_raw().map(|b| b.into_owned());
        assert_eq!(format!("{pieces:?}"), format!("{whole:?}"));
        out.push(format!("{:?} {whole:?} {:?}", f.header, f.read_all()));
    }
    out
}

/// An archive read from its file gives what the same bytes in memory give,
/// also when a byte is damaged or the end is missing.
#[test]
fn file_reads_as_memory() {
    let path = std::env::temp_dir().join(format!("gostd-zip-{}.zip", std::process::id()));
    let name = path.to_str().unwrap();
    let from_file = |b: &[u8]| {
        std::fs::write(&path, b).unwrap();
        all(Reader::open_file(name))
            .join("\n")
            .replace(&format!("readat {name}"), "bytes.Reader.ReadAt")
    };
    let o = archive();
    for i in 0..o.len() {
        let mut m = o.clone();
        m[i] ^= if i % 2 == 0 { 0xff } else { 1 };
        assert_eq!(from_file(&m), all(open(&m)).join("\n"), "byte {i}");
        if i % 16 == 0 {
            assert_eq!(
                from_file(&o[i..]),
                all(open(&o[i..])).join("\n"),
                "from {i}"
            );
        }
    }
    assert_eq!(from_file(&o), all(open(&o)).join("\n"));
    std::fs::remove_file(&path).unwrap();
}

/// A released archive closes its file, for its entries too, and reads the
/// same again once reclaimed.
#[test]
fn release_and_reclaim() {
    let mut data = Vec::new();
    let mut zw = Writer::new(&mut data);
    let header = FileHeader {
        name: "a".into(),
        ..FileHeader::default()
    };
    zw.create_header(header).unwrap();
    zw.write_all(b"text").unwrap();
    zw.close().unwrap();
    let dir = crate::os::mkdir_temp("zip").unwrap();
    let path = crate::path::join(&[dir.path(), "a.zip"]);
    std::fs::write(&path, &data).unwrap();
    let r = Reader::open_file(&path).unwrap();
    let raw = |r: &Reader| r.file[0].open_raw().map(|b| b.into_owned());
    assert_eq!(raw(&r).unwrap(), b"text");
    r.release();
    assert!(raw(&r).unwrap_err().to_string().contains("already closed"));
    r.reclaim().unwrap();
    assert_eq!(raw(&r).unwrap(), b"text");
}
