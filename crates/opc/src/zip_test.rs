use crate::util_test::*;
use crate::*;
use gostd::zip::{DEFLATE, Reader};
use std::rc::Rc;

#[test]
fn build_zip_is_deterministic() {
    let members = [("a", "first"), ("b", "second")];
    let a = zip_of(&members);
    assert_eq!(a, zip_of(&members));
    let z = Reader::new(Rc::new(a)).unwrap();
    assert_eq!(z.file.len(), members.len());
    for (f, (name, body)) in z.file.iter().zip(members) {
        // 0x21 is 1980-01-01, ZIP_STAMP.
        assert_eq!(
            (
                f.name_str().as_ref(),
                f.method,
                f.modified_date,
                f.modified_time
            ),
            (name, DEFLATE, 0x21, 0)
        );
        assert_eq!(f.read_all().unwrap(), body.as_bytes());
    }
}

#[test]
fn part_keys() {
    for (name, want) in [
        ("XL/A.XML", "/xl/a.xml"),
        ("/XL/A.XML", "/xl/a.xml"),
        ("", "/"),
    ] {
        assert_eq!(part_key(name), want);
    }
}
