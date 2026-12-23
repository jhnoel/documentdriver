use crate::util_test::*;
use crate::*;
use gostd::zip::{self, DEFLATE, STORE};
use gostd::{Error, Result};
use std::fs;
use std::io::Write;

pub(crate) fn zip_file(ms: &[(&str, &[u8], u16)]) -> String {
    temp_file("limits.pptx", &plain_zip(ms))
}

fn read_part(p: &Package, name: &str) -> Result<Vec<u8>> {
    p.part(name).unwrap().bytes()
}

#[track_caller]
fn want_limit<T>(r: Result<T>, part: &str) {
    let err: Error = r.err().expect("want ErrLimit");
    assert!(
        err.is(&err_limit()) && err.to_string().contains(part),
        "{err}, want ErrLimit with {part:?}"
    );
}

#[test]
fn part_size() {
    let path = zip_file(&[
        ("small.xml", &[b'a'; 100], DEFLATE),
        ("big.xml", &[b'b'; 101], DEFLATE),
        ("big.bin", &[b'c'; 101], STORE),
    ]);
    let p = open_limits(
        &path,
        Limits {
            max_part_size: 100,
            ..Limits::default()
        },
    );
    read_part(&p, "small.xml").unwrap();
    want_limit(read_part(&p, "big.xml"), "more than 100 bytes");
    want_limit(read_part(&p, "big.bin"), "more than 100 bytes");
}

#[test]
fn total_size() {
    let path = zip_file(&[
        ("a.xml", &[b'a'; 60], DEFLATE),
        ("b.xml", &[b'b'; 60], DEFLATE),
        ("e.xml", b"", STORE),
    ]);
    let p = open_limits(
        &path,
        Limits {
            max_total_size: 100,
            ..Limits::default()
        },
    );
    read_part(&p, "a.xml").unwrap();
    // A part is read once; reading it again costs nothing.
    read_part(&p, "a.xml").unwrap();
    want_limit(read_part(&p, "b.xml"), "in total");
    // Once over, nothing more is read, an empty part included.
    want_limit(read_part(&p, "e.xml"), "in total");
}

/// Reading a forgotten part counts again, whether or not its text is kept.
#[test]
fn total_size_counts_forgotten_parts() {
    for as_text in [false, true] {
        let path = zip_file(&[("a.xml", &[b'a'; 60], DEFLATE)]);
        let p = open_limits(
            &path,
            Limits {
                max_total_size: 100,
                ..Limits::default()
            },
        );
        let pt = p.part("a.xml").unwrap();
        let read = || {
            if as_text {
                pt.original_string().map(drop)
            } else {
                pt.original().map(drop)
            }
        };
        read().unwrap();
        assert!(pt.forget());
        want_limit(
            read(),
            "parts read decompress to more than 100 bytes in total",
        );
    }
}

#[test]
fn ratio() {
    let zeros = vec![0; 4 << 20];
    let path = zip_file(&[
        ("zeros.bin", &zeros, DEFLATE),
        ("small.xml", &[0; 64 << 10], DEFLATE),
    ]);
    // The default ratio limit rejects 4 MiB of zeros (about 1030:1).
    let p = open_limits(&path, Limits::default());
    want_limit(read_part(&p, "zeros.bin"), "1000:1");
    // Below RatioMinSize the ratio is not checked.
    read_part(&p, "small.xml").unwrap();
    // A lower limit with a lower minimum size stops early.
    let p = open_limits(
        &path,
        Limits {
            max_ratio: 10,
            ratio_min_size: 1024,
            ..Limits::default()
        },
    );
    want_limit(read_part(&p, "small.xml"), "10:1");
    // A generous limit reads it.
    let p = open_limits(
        &path,
        Limits {
            max_ratio: 2000,
            ..Limits::default()
        },
    );
    assert_eq!(read_part(&p, "zeros.bin").unwrap().len(), zeros.len());
}

/// Near the ratio the compressed bytes are counted as Go's decoder takes
/// them, to the byte: the message shows them, and they decide.
#[test]
fn ratio_is_counted_exactly() {
    let mut w = gostd::flate::Writer::new(Vec::new(), 9).unwrap();
    w.write_all(&vec![b' '; 1 << 20]).unwrap();
    w.sync_flush().unwrap();
    let body = w.into_inner().repeat(8);
    let mut zw = zip::Writer::new(Vec::new());
    add_raw(&mut zw, "a.xml", DEFLATE, &body, 0, 1);
    zw.close().unwrap();
    let zip = zw.into_inner();
    let p = open_bytes(&zip, Limits::default()).unwrap();
    want_limit(
        read_part(&p, "a.xml"),
        "more than 1000:1 (1048576 bytes from 1033)",
    );
    // 1048576 bytes from 1033 are not more than 1016:1, and it never gets worse.
    let p = open_bytes(
        &zip,
        Limits {
            max_ratio: 1016,
            ..Limits::default()
        },
    )
    .unwrap();
    assert!(!read_part(&p, "a.xml").unwrap_err().is(&err_limit()));
}

/// The bytes read count, not the size the directory declares: a bomb that
/// declares a few bytes stops at the limit, and does not grow past it.
#[test]
fn declared_size_is_not_trusted() {
    let bomb = vec![0; 8 << 20];
    let body = gostd::flate::deflate(&bomb, 9).unwrap();
    for declared in [1, bomb.len()] {
        let mut zw = zip::Writer::new(Vec::new());
        add_raw(&mut zw, "bomb.xml", DEFLATE, &body, 0, declared);
        zw.close().unwrap();
        let p = open_bytes(
            &zw.into_inner(),
            Limits {
                max_part_size: 1 << 20,
                max_ratio: 5000,
                ..Limits::default()
            },
        )
        .unwrap();
        want_limit(read_part(&p, "bomb.xml"), "more than 1048576 bytes");
        // write_to streams under the same limits.
        let mut out = Vec::new();
        want_limit(
            p.part("bomb.xml").unwrap().write_to(&mut out),
            "more than 1048576 bytes",
        );
        assert_eq!(out.len(), (1 << 20) + 1);
    }
}

#[test]
fn entries() {
    let path = zip_file(&[
        ("a.xml", b"<a/>", DEFLATE),
        ("b.xml", b"<b/>", DEFLATE),
        ("c.xml", b"<c/>", DEFLATE),
    ]);
    want_limit(
        open_with_limits(
            &path,
            Limits {
                max_entries: 2,
                ..Limits::default()
            },
        ),
        "3 zip entries",
    );
    open_limits(
        &path,
        Limits {
            max_entries: 3,
            ..Limits::default()
        },
    );
}

/// The second central directory entry points at the first entry's local
/// header, so both members share compressed data.
#[test]
fn shared_data() {
    let mut b = plain_zip(&[
        ("a.xml", b"<a>first</a>", DEFLATE),
        ("b.xml", b"<b>second</b>", DEFLATE),
    ]);
    // Second central directory header: offset of local header at +42.
    let first = index(&b, b"PK\x01\x02");
    let second = first + 1 + index(&b[first + 1..], b"PK\x01\x02");
    b[second + 42..second + 46].fill(0);
    want_limit(open(&temp_file("limits.pptx", &b)), "share compressed data");
}

/// A first entry whose declared data reaches into the second's.
#[test]
fn overlapping_data() {
    let mut b = plain_zip(&[
        ("a.xml", b"<a>first</a>", STORE),
        ("b.xml", b"<b>second</b>", STORE),
    ]);
    let first = index(&b, b"PK\x01\x02");
    b[first + 20..first + 24].copy_from_slice(&80u32.to_le_bytes());
    want_limit(
        open_bytes(&b, Limits::default()),
        "zip entries a.xml and b.xml share compressed data",
    );
}

/// Decompressing through the limits still verifies the CRC-32.
#[test]
fn corrupt_crc() {
    let mut b = plain_zip(&[("a.bin", b"stored bytes", STORE)]);
    let i = index(&b, b"stored bytes");
    b[i] = b'S';
    let err = read_part(&open_mem(&b), "a.bin").unwrap_err();
    assert!(err.is(&zip::err_checksum()), "{err}");
}

/// A member over the part limit does not stop a package from opening,
/// editing other parts and saving: untouched members are copied
/// compressed, never decompressed.
#[test]
fn lazy_copy() {
    let big = b"0123456789abcdef".repeat(1 << 16); // 1 MiB
    let src = testdeck::minimal();
    let p = open_limits(&src, Limits::default());
    p.add_part("/ppt/media/big.bin", &big, "").unwrap();
    p.save().unwrap();
    let q = open_limits(
        &src,
        Limits {
            max_part_size: 512 << 10,
            ..Limits::default()
        },
    );
    want_limit(
        read_part(&q, "/ppt/media/big.bin"),
        "more than 524288 bytes",
    );
    set_off(&q, SLIDE1, "12345");
    let dst = temp_dir() + "/out.pptx";
    q.save_as(&dst).unwrap();
    assert!(read_part(&must_open(&dst), "/ppt/media/big.bin").unwrap() == big);
    assert!(fs::metadata(&dst).unwrap().len() < 1 << 20);
}

/// A member with a damaged local header and an unknown compression method
/// is reported for the header, which is read first.
#[test]
fn damaged_header_before_unknown_method() {
    let mut data = plain_zip(&[("a.xml", b"<a/>", STORE), ("b.xml", b"<b/>", STORE)]);
    let directory = index(&data, b"PK\x01\x02");
    data[directory + 10] = 99; // the first entry's method
    let read = |data: &[u8]| {
        open_mem(data)
            .part("a.xml")
            .unwrap()
            .original()
            .unwrap_err()
            .to_string()
    };
    assert!(read(&data).ends_with("zip: unsupported compression algorithm"));
    data[0] = b'X'; // its local header's signature
    assert!(read(&data).ends_with("zip: not a valid zip file"));
}

/// A package opened again shares the text and the read-only tree the first
/// one holds, shows none of its edits, and counts its own reads.
#[test]
fn open_again_shares_the_original() {
    let path = zip_file(&[("a.xml", b"<a><b/></a>", DEFLATE)]);
    let p = open_limits(
        &path,
        Limits {
            max_total_size: 15,
            ..Limits::default()
        },
    );
    let pt = p.part("a.xml").unwrap();
    let text = pt.original_string().unwrap().unwrap();
    let tree = pt.original_tree().unwrap().unwrap();
    pt.set_bytes(b"<changed/>");

    let again = p.open_again();
    let at = again.part("a.xml").unwrap();
    assert_eq!(&*at.bytes().unwrap(), text.as_bytes());
    assert!(std::ptr::eq(at.original_string().unwrap().unwrap(), text));
    assert!(at.original_tree().unwrap().unwrap().root() == tree.root());
    assert!(at.forget());
    want_limit(
        at.original(),
        "parts read decompress to more than 15 bytes in total",
    );
}

/// What is derived from a member, and its sum, count its bytes once in each
/// package, as a read that keeps them does; the bytes are not kept.
#[test]
fn facts_and_digest_count_as_one_read() {
    let over = "parts read decompress to more than 100 bytes in total";
    let path = zip_file(&[
        ("a.bin", &[b'a'; 60], DEFLATE),
        ("b.bin", &[b'b'; 40], STORE),
        ("c.bin", b"c", STORE),
    ]);
    let open = || {
        open_limits(
            &path,
            Limits {
                max_total_size: 100,
                ..Limits::default()
            },
        )
    };
    let len = |p: &Package, name: &str| p.part(name).unwrap().facts(<[u8]>::len).map(|n| *n);
    let check = |p: &Package| {
        assert_eq!(len(p, "a.bin").unwrap(), 60);
        let a = p.part("a.bin").unwrap();
        assert!(a.m.orig.borrow().is_none(), "the bytes are kept");
        for _ in 0..2 {
            assert_eq!(a.digest().unwrap(), (gostd::hash::sha256(&[b'a'; 60]), 60));
            assert_eq!(len(p, "a.bin").unwrap(), 60);
            assert_eq!(a.write_to(&mut std::io::sink()).unwrap(), 60);
        }
        assert_eq!(a.bytes().unwrap(), [b'a'; 60]);
        // 40 are left: exactly b.
        assert_eq!(p.part("b.bin").unwrap().digest().unwrap().1, 40);
        assert_eq!(len(p, "b.bin").unwrap(), 40);
        want_limit(len(p, "c.bin").map(drop), over);
        // What was read stays readable, as if it had been kept.
        assert_eq!(p.part("b.bin").unwrap().bytes().unwrap(), [b'b'; 40]);
    };
    let p = open();
    check(&p);
    // The packages opened again count from zero, whatever is shared.
    check(&p.open_again());
    check(&p.read_again());
    let q = p.read_again();
    read_part(&q, "b.bin").unwrap();
    read_part(&q, "c.bin").unwrap();
    want_limit(len(&q, "a.bin").map(drop), over);
    let q = p.read_again();
    read_part(&q, "b.bin").unwrap();
    read_part(&q, "c.bin").unwrap();
    want_limit(q.part("a.bin").unwrap().digest().map(drop), over);
    // A forgotten part counts again.
    let q = open();
    assert_eq!(len(&q, "a.bin").unwrap(), 60);
    assert!(q.part("a.bin").unwrap().forget());
    want_limit(read_part(&q, "a.bin").map(drop), over);
}

/// reset_reads gives each unit the total limit of a package just opened:
/// what was read before mark_reads still counts, and is still read, what was
/// read since no longer does.
#[test]
fn reset_reads_counts_from_the_mark() {
    let path = zip_file(&[
        ("a.bin", &[b'a'; 60], DEFLATE),
        ("b.bin", &[b'b'; 40], STORE),
        ("c.bin", b"c", STORE),
    ]);
    let p = open_limits(
        &path,
        Limits {
            max_total_size: 100,
            ..Limits::default()
        },
    );
    let sum = |name: &str| p.part(name).unwrap().digest().map(drop);
    sum("c.bin").unwrap();
    let mark = p.mark_reads();
    for turn in 0..3 {
        assert_eq!(p.reset_reads(mark) == 0, turn == 0, "turn {turn}");
        sum("a.bin").unwrap();
        sum("a.bin").unwrap();
        sum("c.bin").unwrap();
        want_limit(
            sum("b.bin"),
            "parts read decompress to more than 100 bytes in total",
        );
    }
}

/// A part that is damaged gives facts and digest the error reading it gives,
/// and one that was edited its current bytes.
#[test]
fn facts_of_damaged_and_edited_parts() {
    let mut data = plain_zip(&[("a.xml", b"<a>1</a>", STORE), ("b.xml", b"<b/>", STORE)]);
    let at = index(&data, b"<a>1");
    data[at + 3] = b'2';
    let want = open_mem(&data)
        .part("a.xml")
        .unwrap()
        .bytes()
        .unwrap_err()
        .to_string();
    let p = open_mem(&data);
    let a = p.part("a.xml").unwrap();
    assert_eq!(a.facts(<[u8]>::len).unwrap_err().to_string(), want);
    assert_eq!(a.digest().unwrap_err().to_string(), want);
    let b = p.part("b.xml").unwrap();
    assert_eq!(*b.facts(<[u8]>::len).unwrap(), 4);
    b.set_bytes(b"<b>new</b>");
    assert_eq!(*b.facts(<[u8]>::len).unwrap(), 10);
    assert_eq!(
        b.digest().unwrap(),
        (gostd::hash::sha256(b"<b>new</b>"), 10)
    );
}

/// The packages read_again gives share one tree of a part, counted in each;
/// the one it was called on, and those open_again gives, have their own.
#[test]
fn read_again_shares_trees() {
    let path = zip_file(&[("a.xml", b"<a><b/></a>", DEFLATE)]);
    let p = open_limits(
        &path,
        Limits {
            max_total_size: 11,
            ..Limits::default()
        },
    );
    let root = |p: &Package| p.part("a.xml").unwrap().tree().unwrap().root().unwrap();
    let own = root(&p);
    let (q, r) = (p.read_again(), p.read_again());
    assert!(root(&q) == root(&r) && root(&q) != own && root(&p.open_again()) != root(&q));
    own.set_attr("x", "1").unwrap();
    assert!(root(&p.read_again()).attr("x").is_none());
    assert!(q.part("a.xml").unwrap().forget() || root(&q) == root(&r));
    let small = open_limits(
        &path,
        Limits {
            max_total_size: 10,
            ..Limits::default()
        },
    );
    want_limit(
        small.read_again().part("a.xml").unwrap().tree().map(drop),
        "more than 10 bytes in total",
    );
}
