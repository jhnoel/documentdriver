use crate::testdeck_test::temp_file;
use crate::util_test::*;
use crate::*;
use gostd::Result;
use gostd::zip::DEFLATE;
use std::fs;

/// An XML part of n bytes.
fn xml(n: usize) -> Vec<u8> {
    format!("<a>{}</a>", "x".repeat(n - 7)).into_bytes()
}

/// An edit that makes part name an XML part of n bytes.
fn set(name: &'static str, n: usize) -> Box<dyn Fn(&Package)> {
    Box::new(move |p| p.part(name).unwrap().set_bytes(&xml(n)))
}

/// A save the package's own limits would not let be read back is refused as
/// reading it would be, by every way to save and with the files as they were;
/// the same edit with room is saved, and what it saved reads under the same
/// limits.
#[test]
fn save_keeps_limits() {
    let d = Limits::default();
    let part = |max_part_size| Limits { max_part_size, ..d };
    let total = |max_total_size| Limits {
        max_total_size,
        ..d
    };
    let ratio = |ratio_min_size| Limits {
        max_ratio: 100,
        ratio_min_size,
        ..d
    };
    let add = || -> Box<dyn Fn(&Package)> {
        Box::new(|p| p.add_part("/c.xml", &xml(50), "").map(drop).unwrap())
    };
    let grow = Box::new(|p: &Package| {
        let pt = p.part("a.xml").unwrap();
        let patch = ooxml_splice::new(pt.original_string().unwrap().unwrap());
        patch.replace(3, 3, "y".repeat(11)).unwrap();
        pt.set_patch(&patch).unwrap();
    });
    let part_over =
        "/a.xml: opc: package exceeds a safety limit: part decompresses to more than 110 bytes";
    let cases: Vec<(Box<dyn Fn(&Package)>, Limits, Limits, &str)> = vec![
        (set("a.xml", 111), part(110), part(111), part_over),
        (grow, part(110), part(111), part_over),
        (
            add(),
            total(249),
            total(250),
            "/c.xml: opc: package exceeds a safety limit: parts read decompress to more than 249 bytes in total",
        ),
        (
            set("b.xml", 120),
            total(219),
            total(220),
            "/b.xml: opc: package exceeds a safety limit: parts read decompress to more than 219 bytes in total",
        ),
        // The input is over the total already: the save does not make it so.
        (
            add(),
            Limits {
                max_entries: 3,
                ..d
            },
            Limits {
                max_entries: 4,
                max_total_size: 150,
                ..d
            },
            "/c.xml: opc: package exceeds a safety limit: 4 zip entries (limit 3)",
        ),
        (
            set("a.xml", 5000),
            ratio(5000),
            ratio(5001),
            "part decompresses at more than 100:1 (5000 bytes from ",
        ),
    ];
    for (edit, tight, room, want) in cases {
        let path = temp_file(
            "limits.pptx",
            &plain_zip(&[
                ("a.xml", &xml(100), DEFLATE),
                ("b.xml", &xml(100), DEFLATE),
                ("m.bin", &[0; 900], DEFLATE),
            ]),
        );
        let out = temp_file("out.pptx", b"before");
        let (input, before) = (snap(&path), snap(&out));
        let dir = path.rsplit_once('/').unwrap().0;
        let entries = dir_entries(dir);
        let ways: [&dyn Fn(&Package) -> Result<()>; 4] = [
            &|p| p.save(),
            &|p| p.save_as(&out),
            &|p| p.seal().map(drop),
            &|p| p.write_zip(&mut std::io::sink()),
        ];
        for save in ways {
            let p = open_limits(&path, tight);
            edit(&p);
            let err = save(&p).unwrap_err();
            assert!(
                err.is(&err_limit()) && err.to_string().contains(want),
                "{err}, want {want}"
            );
            assert_untouched(&path, &input);
            assert_untouched(&out, &before);
        }
        assert_eq!(dir_entries(dir), entries);
        let p = open_limits(&path, room);
        edit(&p);
        p.save().unwrap();
        assert_ne!(fs::read(&path).unwrap(), input.data);
        let p = open_limits(&path, room);
        p.part("a.xml").unwrap().bytes().unwrap();
    }
}
