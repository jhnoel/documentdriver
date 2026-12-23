use crate::util_test::*;
use crate::*;
use gostd::zip::DEFLATE;
use std::fs;
use std::rc::Rc;

const SRC: &str = "<?xml version=\"1.0\" encoding=\"UTF-16\"?><a><b>é€</b></a>";
const TEXT: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><a><b>é€</b></a>";

/// s in UTF-16, little endian, with its byte order mark.
fn in_utf16(s: &str) -> Vec<u8> {
    let units = std::iter::once(0xFEFF).chain(s.encode_utf16());
    units.flat_map(u16::to_le_bytes).collect()
}

/// A package with two UTF-16 parts, a.xml and b.xml.
fn utf16_package() -> Rc<Package> {
    let (types, body) = (
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"/>",
        in_utf16(SRC),
    );
    must_open(&temp_file(
        "in.pptx",
        &plain_zip(&[
            ("[Content_Types].xml", types.as_bytes(), DEFLATE),
            ("a.xml", &body, DEFLATE),
            ("b.xml", &body, DEFLATE),
        ]),
    ))
}

/// A part stored in UTF-16 is read as text in UTF-8 while its bytes stay the
/// stored ones, and a save writes only the part that changed in UTF-8,
/// however it was changed.
#[test]
fn part() {
    let by_tree = |pt: &Part| {
        let b = pt.tree().unwrap().root().unwrap().first_child().unwrap();
        b.set_text("ü").unwrap();
        TEXT.replace("é€", "ü")
    };
    let by_patch = |pt: &Part| {
        let src = pt.original_string().unwrap().unwrap();
        let patch = ooxml_splice::new(src);
        let (from, to) = (src.find("<b>").unwrap(), src.find("</a>").unwrap());
        patch.replace(from as i64, to as i64, "<b/>").unwrap();
        pt.set_patch(&patch).unwrap();
        TEXT.replace("<b>é€</b>", "<b/>")
    };
    let by_bytes = |pt: &Part| {
        pt.set_bytes(&in_utf16(&SRC.replace('é', "ü")));
        TEXT.replace('é', "ü")
    };
    let edits: [&dyn Fn(&Part) -> String; 3] = [&by_tree, &by_patch, &by_bytes];
    for edit in edits {
        let p = utf16_package();
        let pt = p.part("a.xml").unwrap();
        let stored = in_utf16(SRC);
        assert_eq!(pt.bytes().unwrap(), stored);
        assert_eq!(pt.text().unwrap(), TEXT.as_bytes());
        pt.tree().unwrap();
        assert_eq!(pt.bytes().unwrap(), stored);
        assert_eq!(*pt.original().unwrap(), *stored);
        assert!(p.changed_parts().unwrap().is_empty());
        let want = edit(&pt);
        assert_eq!(pt.text().unwrap(), want.as_bytes());
        let out = format!("{}/out.pptx", temp_dir());
        p.save_as(&out).unwrap();
        let q = must_open(&out);
        assert_eq!(q.part("a.xml").unwrap().bytes().unwrap(), want.as_bytes());
        assert_eq!(q.part("b.xml").unwrap().bytes().unwrap(), stored);
    }
}

/// Writing the text a UTF-16 part has already is no change: the save writes
/// the input's bytes.
#[test]
fn same_text() {
    let p = utf16_package();
    p.part("a.xml").unwrap().set_bytes(TEXT.as_bytes());
    p.part("b.xml").unwrap().set_bytes(&in_utf16(SRC));
    assert!(p.changed_parts().unwrap().is_empty());
    let out = format!("{}/out.pptx", temp_dir());
    p.save_as(&out).unwrap();
    assert_eq!(fs::read(&out).unwrap(), fs::read(p.path()).unwrap());
}

/// A new XML part is stored in UTF-8, and a new part that is not XML as it is
/// given.
#[test]
fn add_part() {
    let p = utf16_package();
    let body = in_utf16(SRC);
    for (name, want) in [("/c.xml", TEXT.as_bytes()), ("/c.bin", &body)] {
        let pt = p.add_part(name, &body, "").unwrap();
        assert_eq!(pt.bytes().unwrap(), want, "{name}");
    }
}

/// Malformed UTF-16 is refused by the tree and kept as it is.
#[test]
fn malformed() {
    let odd = [in_utf16(SRC), b"x".to_vec()].concat();
    let lone = [in_utf16("<a>"), vec![0, 0xD8]].concat();
    let p = open_mem(&plain_zip(&[
        ("odd.xml", &odd, DEFLATE),
        ("lone.xml", &lone, DEFLATE),
    ]));
    for (name, want) in [("odd.xml", odd), ("lone.xml", lone)] {
        let pt = p.part(name).unwrap();
        assert!(pt.tree().is_err(), "{name}");
        assert_eq!(pt.bytes().unwrap(), want);
    }
}

/// The decoded text counts against the limits of a part and of all parts,
/// also when the stored bytes are within them, once for each read, and the
/// depth limit holds for it.
#[test]
fn limits() {
    let long = in_utf16(&format!("<a>{}</a>", "€".repeat(100))); // 216 bytes, 307 as UTF-8
    let n = ooxml_tree::MAX_DEPTH as usize + 1;
    let deep = in_utf16(&("<a>".repeat(n) + &"</a>".repeat(n)));
    let path = temp_file(
        "limits.pptx",
        &plain_zip(&[("long.xml", &long, DEFLATE), ("deep.xml", &deep, DEFLATE)]),
    );
    for (max_part_size, max_total_size, want) in [
        (306, 0, "more than 306 bytes"),
        (0, 522, "more than 522 bytes in total"),
        (307, 523, ""),
    ] {
        let l = Limits {
            max_part_size,
            max_total_size,
            max_ratio: 0,
            ratio_min_size: 0,
            max_entries: 0,
        };
        let p = open_limits(&path, l);
        let pt = p.part("long.xml").unwrap();
        assert_eq!(pt.bytes().unwrap().len(), 216);
        for _ in 0..2 {
            match pt.tree() {
                Ok(_) => assert_eq!(want, ""),
                Err(err) => assert!(
                    !want.is_empty() && err.is(&err_limit()) && err.to_string().contains(want),
                    "{err}"
                ),
            }
        }
    }
    let p = must_open(&path);
    let err = p.part("deep.xml").unwrap().tree().err().unwrap();
    assert!(err.to_string().contains("512"), "{err}");
}

/// A part read and forgotten in each turn (reset_reads) counts its stored
/// bytes and its text once in each, however often the turn reads it before
/// it forgets it; one that is kept counts neither again.
#[test]
fn turns() {
    let long = in_utf16(&format!("<a>{}</a>", "€".repeat(100))); // 216 bytes, 307 as UTF-8
    let path = temp_file("turns.pptx", &plain_zip(&[("long.xml", &long, DEFLATE)]));
    let l = Limits {
        max_total_size: 523,
        ..Limits::default()
    };
    for (forget, later) in [(true, 523), (false, 0)] {
        let p = open_limits(&path, l);
        let pt = p.part("long.xml").unwrap();
        let mark = p.mark_reads();
        for turn in 0..3 {
            for _ in 0..2 {
                let text = pt.original_string().unwrap().unwrap();
                assert_eq!(text.len(), 307, "turn {turn}");
            }
            assert!(!forget || pt.forget(), "turn {turn}");
            let want = if turn == 0 { 523 } else { later };
            assert_eq!(p.reset_reads(mark), want, "forget {forget}, turn {turn}");
        }
    }
}
