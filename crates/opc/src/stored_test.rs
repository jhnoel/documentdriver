use crate::util_test::*;
use gostd::hash::crc32;
use gostd::zip::{DEFLATE, FileHeader, STORE, Writer, err_checksum};
use std::io::Write;

/// A zip with a deflated a.xml holding body, and a stored bad.xml holding
/// bad under a checksum that does not match it.
fn stored_zip(body: &str, bad: &str) -> Vec<u8> {
    let mut zw = Writer::new(Vec::new());
    zw.create_header(FileHeader {
        name: "a.xml".into(),
        method: DEFLATE,
        modified: Some(crate::zip_stamp().unix()),
        ..Default::default()
    })
    .unwrap();
    zw.write_all(body.as_bytes()).unwrap();
    add_raw(
        &mut zw,
        "bad.xml",
        STORE,
        bad.as_bytes(),
        crc32(bad.as_bytes()) ^ 1,
        bad.len(),
    );
    zw.close().unwrap();
    zw.into_inner()
}

/// The same stored member compares equal without being decompressed (a
/// corrupt one included, and after a save copies it through); a different
/// stored form, an edited part and a missing one do not.
#[test]
fn same_stored() {
    let x = open_mem(&stored_zip("<a>one</a>", "<b/>"));
    let y = open_mem(&stored_zip("<a>one</a>", "<b/>"));
    let z = open_mem(&stored_zip("<a>two</a>", "<c/>"));
    assert!(
        x.part("/bad.xml")
            .unwrap()
            .bytes()
            .unwrap_err()
            .is(&err_checksum())
    );
    // A save copies untouched members compressed.
    let mut saved = Vec::new();
    x.write_zip(&mut saved).unwrap();
    let s = open_mem(&saved);
    for (q, part, want) in [
        (&y, "/a.xml", true),
        (&y, "/bad.xml", true),
        (&s, "/bad.xml", true),
        (&z, "/a.xml", false),
        (&z, "/bad.xml", false),
        (&y, "/none.xml", false),
        (&y, "/A.XML", true),
    ] {
        assert_eq!(x.same_stored(q, part).unwrap(), want, "{part}");
    }
    // An edited part is not its stored form, even when its new bytes are
    // the old ones.
    y.part("/a.xml").unwrap().set_bytes(b"<a>one</a>");
    assert!(!x.same_stored(&y, "/a.xml").unwrap());
}
