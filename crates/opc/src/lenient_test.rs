//! Damaged packages: they open, read where they can, and save.
use crate::util_test::*;
use crate::*;
use gostd::flate::{DEFAULT_COMPRESSION, deflate};
use gostd::hash::crc32;
use gostd::zip::{DEFLATE, FileHeader, Reader, STORE, Writer};
use std::fs;
use std::io::Write;
use std::rc::Rc;

const TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#;

fn zip_file(ms: &[(&str, &str)]) -> String {
    let ms: Vec<_> = ms
        .iter()
        .map(|(n, b)| (*n, b.as_bytes(), DEFLATE))
        .collect();
    temp_file("p.zip", &plain_zip(&ms))
}

fn set_x(p: &Package, name: &str) {
    p.part(name)
        .unwrap()
        .tree()
        .unwrap()
        .root()
        .unwrap()
        .set_attr("x", "1")
        .unwrap();
}

/// A duplicate entry does not stop opening, editing or saving; the first
/// entry is the part, and the second is copied through untouched.
#[test]
fn duplicate_part_name_first_wins() {
    let path = zip_file(&[
        ("[Content_Types].xml", TYPES),
        ("a.xml", "<a>first</a>"),
        ("b.xml", "<b/>"),
        ("A.xml", "<a>second</a>"),
    ]);
    let p = must_open(&path);
    let notes = p.notes();
    assert!(notes.len() == 1 && notes[0].contains("/A.xml"), "{notes:?}");
    assert_eq!(
        p.part("/a.xml").unwrap().original().unwrap(),
        b"<a>first</a>"
    );
    set_x(&p, "/b.xml");
    p.save_and_close().unwrap();
    let names: Vec<_> = raw_entries(&path).0.iter().map(RawEntry::name).collect();
    assert_eq!(names, ["[Content_Types].xml", "a.xml", "b.xml", "A.xml"]);
}

/// An entry with data whose name ends in a slash is no part: the package
/// opens with a note, and a save copies the entry as it is. An empty one is
/// a directory, which needs no note.
#[test]
fn an_entry_with_data_under_a_directorys_name_is_kept() {
    for descriptor in [false, true] {
        let mut zw = Writer::new(Vec::new());
        let body = deflate(b"<b/>", DEFAULT_COMPRESSION).unwrap();
        for (name, body, method) in [
            ("[Content_Types].xml", TYPES.as_bytes(), STORE),
            ("a.xml", b"<a/>", STORE),
            ("b.xm/", &body, DEFLATE),
            ("c/", b"", STORE),
        ] {
            let plain: &[u8] = if method == STORE { body } else { b"<b/>" };
            zw.create_raw(FileHeader {
                name: name.into(),
                method,
                flags: if descriptor && !body.is_empty() { 8 } else { 0 },
                crc32: crc32(plain),
                compressed_size64: body.len() as u64,
                uncompressed_size64: plain.len() as u64,
                ..Default::default()
            })
            .unwrap();
            zw.write_all(body).unwrap();
        }
        zw.close().unwrap();
        let path = temp_file("p.zip", &zw.into_inner());
        let entry = |path: &str| {
            let z = Reader::new(Rc::new(fs::read(path).unwrap())).unwrap();
            let f = z.file.iter().find(|f| f.header.name == b"b.xm/").unwrap();
            (f.open_raw().unwrap().to_vec(), f.crc32, f.flags)
        };
        let before = entry(&path);
        assert_eq!(before.0, body);
        let p = must_open(&path);
        let notes = p.notes();
        assert!(notes.len() == 1 && notes[0].contains("b.xm/"), "{notes:?}");
        assert!(!p.has("/b.xm/"));
        set_x(&p, "/a.xml");
        p.save_and_close().unwrap();
        assert_eq!(entry(&path), before);
        assert_eq!(must_open(&path).notes(), notes);
    }
}

/// A content types stream whose root is not Types opens; it declares
/// nothing, and writing to it fails.
#[test]
fn content_types_wrong_root() {
    let path = zip_file(&[("[Content_Types].xml", "<Wrong/>"), ("a.xml", "<a/>")]);
    let p = must_open(&path);
    assert!(p.content_types().unwrap().lookup("/a.xml").is_none());
    assert!(p.registers_types().unwrap_err().is(&err_content_types()));
    let err = p
        .add_part("/b.xml", b"<b/>", "application/xml")
        .err()
        .unwrap();
    assert!(err.is(&err_content_types()), "{err}");
    assert!(!p.has("/b.xml"), "a refused AddPart added the part");
    // An edit that adds no part saves, the stream copied through.
    set_x(&p, "/a.xml");
    p.save_and_close().unwrap();
    let zr = Reader::new(Rc::new(fs::read(&path).unwrap())).unwrap();
    assert_eq!(zr.file[0].read_all().unwrap(), b"<Wrong/>");
    let notes = p.notes();
    assert!(
        notes.len() == 1 && notes[0].contains("<Wrong>"),
        "{notes:?}"
    );
}

/// A member nothing reads is copied through as its original raw entry by
/// Save and by WriteZip, bad CRC and all, while another is edited.
#[test]
fn damaged_member_copied_raw() {
    let mut zw = Writer::new(Vec::new());
    for (name, body) in [
        ("[Content_Types].xml", TYPES),
        ("word/document.xml", r#"<doc a="1"/>"#),
    ] {
        zw.create(name).unwrap();
        zw.write_all(body.as_bytes()).unwrap();
    }
    add_raw(
        &mut zw,
        "word/unused.xml",
        STORE,
        b"<unused/>",
        0xdeadbeef,
        9,
    );
    zw.close().unwrap();
    let path = temp_file("damaged.docx", &zw.into_inner());
    let (before, _) = raw_entries(&path);
    let p = must_open(&path);
    p.part("/word/document.xml")
        .unwrap()
        .set_bytes(br#"<doc a="2"/>"#);
    let mut out = Vec::new();
    p.write_zip(&mut out).unwrap();
    let copy = temp_file("snap.docx", &out);
    p.save_and_close().unwrap();
    for out in [path, copy] {
        let (after, _) = raw_entries(&out);
        assert_eq!(after.len(), 3);
        assert!(after[2].local.is_some());
        assert_eq!(before[2], after[2], "the damaged member changed");
    }
}

const DAMAGED: [&str; 4] = [
    "/customXml/item1.xml",
    "/word/badcrc.xml",
    "/word/corrupt.xml",
    "/word/short.xml",
];

/// A package with a wrong CRC, a corrupt deflate stream, one cut short,
/// and an XML part that is not well formed. Its directory is sound.
fn defects_zip() -> String {
    let mut zw = Writer::new(Vec::new());
    for (name, body) in [
        ("[Content_Types].xml", TYPES),
        ("word/document.xml", r#"<doc a="1"/>"#),
        ("customXml/item1.xml", "\0junk<a/>"),
    ] {
        zw.create(name).unwrap();
        zw.write_all(body.as_bytes()).unwrap();
    }
    let full = r#"<slide n="1"/>"#.repeat(200).into_bytes();
    let deflated = deflate(&full, DEFAULT_COMPRESSION).unwrap();
    add_raw(
        &mut zw,
        "word/badcrc.xml",
        STORE,
        b"<unused/>",
        0xdeadbeef,
        9,
    );
    add_raw(
        &mut zw,
        "word/corrupt.xml",
        DEFLATE,
        &[0xff; 64],
        crc32(&full),
        full.len(),
    );
    add_raw(
        &mut zw,
        "word/short.xml",
        DEFLATE,
        &deflated[..deflated.len() / 2],
        crc32(&full),
        full.len(),
    );
    zw.close().unwrap();
    temp_file("defects.docx", &zw.into_inner())
}

/// Reading damaged parts fails at the part; a no-op save, after every part
/// was read or tried, writes nothing, and the seal is the file's bytes; an
/// edit elsewhere saves, the damaged members copied as their raw entries.
#[test]
fn defects_never_block_a_save() {
    let path = defects_zip();
    age_file(&path);
    let s = snap(&path);
    let p = must_open(&path);
    for name in p.names() {
        let err = p.part(&name).unwrap().tree().err();
        assert_eq!(
            err.is_some(),
            DAMAGED.contains(&name.as_str()),
            "{name}: {err:?}"
        );
    }
    assert!(p.changed_parts().unwrap().is_empty());
    let sealed = p.seal().unwrap();
    assert!(!sealed.changed() && sealed.bytes() == s.data);
    p.save().unwrap();
    assert_untouched(&path, &s);

    let (before, _) = raw_entries(&path);
    let p = must_open(&path);
    p.part("/word/document.xml")
        .unwrap()
        .set_bytes(br#"<doc a="2"/>"#);
    p.save_and_close().unwrap();
    let (after, _) = raw_entries(&path);
    assert_eq!(after.len(), before.len());
    for (b, a) in before.iter().zip(&after) {
        if DAMAGED.contains(&format!("/{}", b.name()).as_str()) {
            assert_eq!(b.stored(), a.stored());
        }
    }
}

/// A member whose data cannot be decompressed or whose XML is not well
/// formed is a PartError naming the part, saying which.
#[test]
fn damaged_member_explain() {
    let p = must_open(&defects_zip());
    for name in DAMAGED {
        let err = p.part(name).unwrap().tree().err().unwrap();
        let want = match name {
            "/customXml/item1.xml" => {
                "customXml/item1.xml is not well-formed XML (line 1: ".to_string()
            }
            _ => format!("{} cannot be read: its zip member is damaged", &name[1..]),
        };
        assert!(
            explained::<PartError>(&err).starts_with(&want),
            "{name}: {err}"
        );
    }
}

/// An archive cut short anywhere is refused or read with errors, never a
/// crash.
#[test]
fn truncated_archives() {
    let b = fs::read(testdeck::minimal()).unwrap();
    for n in (0..b.len()).step_by(37).chain(b.len() - 30..b.len()) {
        let err = open_bytes(&b[..n], Limits::default())
            .err()
            .expect("opened a cut archive");
        assert_eq!(
            explained::<OpenError>(&err),
            "the file is not a zip package"
        );
    }
}

/// Every byte of a small package changed in turn: reading all of it may
/// fail, never crash, and stays within the limits.
#[test]
fn flipped_bytes() {
    let b = zip_of(&[("[Content_Types].xml", TYPES), ("a.xml", "<a>text</a>")]);
    for i in 0..b.len() {
        for x in [0xFF, 0x01, 0x80] {
            let mut b = b.clone();
            b[i] ^= x;
            if let Ok(p) = open_bytes(&b, Limits::default()) {
                for name in p.names() {
                    drop(p.part(&name).unwrap().tree());
                }
                let mut out = Vec::new();
                drop(p.write_zip(&mut out));
            }
        }
    }
}
