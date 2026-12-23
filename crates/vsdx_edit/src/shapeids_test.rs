//! Tests of the refusal's wording, from shapeids_test.go.
use super::*;

#[test]
fn exhausted_reason() {
    let mut x = ShapeIDsExhausted {
        page: "page0".into(),
        highest: u32::MAX,
        need: 1,
        by: "page0/s2".into(),
        named: true,
    };
    assert_eq!(
        x.reason(),
        "page0 has no shape ID above 4294967295 (named by page0/s2)"
    );
    (x.need, x.named) = (3, false);
    assert_eq!(
        x.reason(),
        "page0 has no shape ID above 4294967295 (held by page0/s2)"
    );
    x.highest = u32::MAX - 1;
    assert_eq!(
        x.reason(),
        "page0 has no 3 shape IDs above 4294967294 (held by page0/s2)"
    );
    assert_eq!(
        Error::of(x).to_string(),
        "vsdx edit: page0 has no 3 shape IDs above 4294967294 (held by page0/s2)"
    );
}

#[test]
fn page_ids_keep_the_highest() {
    let ids = PageIDs::default();
    ids.hold(0);
    assert!(ids.held_any.get());
    ids.hold(7);
    ids.hold(3);
    assert_eq!(ids.held.get(), 7);
    ids.name(9, &mut || ShapeRef {
        id: 2,
        dup: 1,
        ok: true,
    });
    ids.name(9, &mut || {
        panic!("asked for the namer of an ID that is not a new highest")
    });
    assert_eq!((ids.named.get(), ids.namer.get().id), (9, 2));
}
