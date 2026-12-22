//! The body of Go's FuzzOpen on its seeds.
use crate::util_test::*;
use crate::*;
use std::fs;

const LIMITS: Limits = Limits {
    max_part_size: 1 << 20,
    max_total_size: 4 << 20,
    max_entries: 1000,
    max_ratio: 0,
    ratio_min_size: 0,
};

/// Opens arbitrary bytes and reads everything a command might. None of it
/// may panic, and no part may decompress past the limits.
fn check(b: &[u8]) {
    let Ok(p) = open_with_limits(&temp_file("fuzz.pptx", b), LIMITS) else {
        return;
    };
    if let Ok(ct) = p.content_types() {
        for name in p.names() {
            ct.lookup(&name);
        }
    }
    let mut total = 0;
    for name in p.names() {
        let pt = p.part(&name).unwrap();
        let Ok(orig) = pt.original() else {
            continue;
        };
        assert!(orig.len() as i64 <= LIMITS.max_part_size);
        total += orig.len() as i64;
        if p.is_xml(&name) && pt.tree().is_err() || name.ends_with(".rels") {
            continue;
        }
        let Ok(rels) = p.rels(&name) else {
            continue;
        };
        for r in rels.all() {
            drop(rels.target_part(&r));
        }
        set_targets(&rels);
    }
    assert!(total <= LIMITS.max_total_size);
}

/// Setting a relationship's own target leaves it as it was, and a new
/// target reads back from Get. The first relationship of each id is the
/// one Get and SetTarget address.
fn set_targets(rels: &Rels) {
    const LOC: &str = "#'A&\"<B'!A1";
    for r in rels.all() {
        if rels.get(&r.id).as_ref() != Some(&r) {
            continue; // a later duplicate of the id
        }
        rels.set_target(&r.id, &r.target).unwrap();
        assert_eq!(rels.get(&r.id).as_ref(), Some(&r));
        rels.set_target(&r.id, LOC).unwrap();
        assert_eq!(rels.get(&r.id).unwrap().target, LOC);
    }
}

#[test]
fn open_seeds() {
    for path in [testdeck::minimal(), testdeck::quirky()] {
        check(&fs::read(path).unwrap());
    }
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/fuzz/FuzzOpen");
    let mut n = 0;
    for name in dir_entries(dir) {
        let seed = fs::read_to_string(format!("{dir}/{name}")).unwrap();
        let lit = seed
            .lines()
            .nth(1)
            .unwrap()
            .strip_prefix("[]byte(")
            .unwrap()
            .strip_suffix(')')
            .unwrap();
        check(&gostd::strconv::unquote_bytes(lit).unwrap());
        n += 1;
    }
    assert_eq!(n, 5);
}

/// The limits hold on a member that decompresses past them, so the checks
/// above are known to bite.
#[test]
fn limits_hold() {
    let big = b"<a/>".repeat(1 << 19);
    let p = open_limits(
        &temp_file(
            "big.pptx",
            &plain_zip(&[("big.xml", &big, gostd::zip::DEFLATE)]),
        ),
        LIMITS,
    );
    assert!(
        p.part("big.xml")
            .unwrap()
            .bytes()
            .unwrap_err()
            .is(&err_limit())
    );
}
