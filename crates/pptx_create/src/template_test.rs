use crate::template::members;
use crate::*;
use std::path::PathBuf;

/// STAMP is the clock of the golden members, the default of `--clock`.
const STAMP: &str = "2000-01-01T00:00:00Z";

/// golden is the directory of the template's members as reviewed files.
fn golden() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/pptx/create/blank")
}

/// The template's members are the golden files, and there is no other file.
/// PPTX_CREATE_UPDATE=1 rewrites them.
#[test]
fn golden_members() {
    let update = std::env::var_os("PPTX_CREATE_UPDATE").is_some();
    let members = members(&Look::default(), STAMP);
    for (name, body) in &members {
        let path = golden().join(name);
        if update {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, body).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(*body == want, "{name} is not the golden file");
    }
    let mut dirs = vec![golden()];
    let mut files = 0;
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                files += 1;
            }
        }
    }
    assert_eq!(files, members.len() + 1, "the members and PROVENANCE.md");
}

/// Every part is well formed, and is one the content types name.
#[test]
fn parts_are_well_formed() {
    for size in [Size::Wide, Size::Standard] {
        let look = Look {
            size,
            heading: "A & <B>".into(),
            ..Look::default()
        };
        let members = members(&look, STAMP);
        let types = &members[0].1;
        for (name, body) in &members[1..] {
            ooxml_tree::parse(body.as_bytes()).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(
                name.ends_with(".rels") || types.contains(&format!("\"/{name}\"")),
                "{name} has no content type"
            );
        }
    }
}

/// luminance is the relative luminance of RRGGBB, as WCAG defines it.
fn luminance(hex: &str) -> f64 {
    let part = |i: usize| {
        let c = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(0) + 0.7152 * part(2) + 0.0722 * part(4)
}

/// White text on every default accent, and an accent as text on white,
/// has the contrast WCAG asks of ordinary text.
#[test]
fn accents_carry_white_text() {
    for accent in ACCENTS {
        let contrast = 1.05 / (luminance(accent) + 0.05);
        assert!(contrast >= 4.5, "{accent}: {contrast:.2}");
    }
}

/// Boxes stay on the slide at both sizes.
#[test]
fn boxes_are_on_the_slide() {
    for size in [Size::Wide, Size::Standard] {
        for (name, body) in members(
            &Look {
                size,
                ..Look::default()
            },
            STAMP,
        ) {
            if !name.contains("slideLayout") && !name.contains("slideMaster") {
                continue;
            }
            for frame in body.split("<a:off ").skip(1) {
                let num = |attr: &str| -> i64 {
                    let at = frame.find(attr).unwrap() + attr.len();
                    frame[at..].split('"').next().unwrap().parse().unwrap()
                };
                let (x, y, w, h) = (num("x=\""), num("y=\""), num("cx=\""), num("cy=\""));
                assert!(
                    x >= 0 && y >= 0 && w >= 0 && h >= 0,
                    "{name}: {x} {y} {w} {h}"
                );
                assert!(x + w <= size.width() * 12700, "{name}: {x} + {w}");
                assert!(y + h <= 540 * 12700, "{name}: {y} + {h}");
            }
        }
    }
}

#[test]
fn accents_and_fonts_are_read() {
    let mut look = Look::default();
    look.set_accents("#c0392b, #1F4E79").unwrap();
    assert_eq!(look.accents[..3], ["C0392B", "1F4E79", ACCENTS[2]]);
    look.set_fonts("Georgia").unwrap();
    assert_eq!(
        (&*look.heading, &*look.body),
        ("Georgia", "Georgia"),
        "one font is for all text"
    );
    look.set_fonts("Georgia, Arial").unwrap();
    assert_eq!((&*look.heading, &*look.body), ("Georgia", "Arial"));
    look.set_accents("c0392b, #abc").unwrap();
    assert_eq!(look.accents[..2], ["C0392B", "AABBCC"]);
    for bad in ["", "#C0392", "#C0392G", "#C0392B,", "red"] {
        let err = look.set_accents(bad).unwrap_err().to_string();
        assert!(err.contains("--accents"), "{bad}: {err}");
    }
    let seven = ["#000000"; 7].join(",");
    assert!(look.set_accents(&seven).is_err());
    let long = "x".repeat(32);
    for bad in ["", "A,", "A,B,C", "+mn-lt", "a\nb", long.as_str()] {
        assert!(look.set_fonts(bad).is_err(), "{bad:?}");
    }
}
