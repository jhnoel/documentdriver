//! The ids, indexes and file names slide.add and slide.duplicate give, on
//! decks whose lists hold values no slide or comment has any more.
use crate::deck_test::slides_with;
use crate::laws_slide_test::{Pkg, apply_fixed};

const PRES: &str = "ppt/presentation.xml";
const ADD: &str = r#"{"op":"slide.add","layout":"slideLayout1"}"#;
const DUPLICATE: &str = r#"{"op":"slide.duplicate","at":"slide2"}"#;

/// after applies ops to slides with edits and returns the deck's parts, or
/// the error.
fn after(edits: &[(&str, &str, &str)], ops: &[&str]) -> Result<Pkg, String> {
    let path = slides_with(edits);
    let ops: Vec<String> = ops.iter().map(|op| op.to_string()).collect();
    apply_fixed(&path, &path, &ops).map_err(|e| e.to_string())?;
    Ok(Pkg::open(&path).unwrap())
}

/// text is the part name of p.
fn text(p: &Pkg, name: &str) -> String {
    String::from_utf8(p.bytes(name).to_vec()).unwrap()
}

/// A new slide's id is above every id the slide list and the sections hold,
/// an id with spaces around it and one no slide has any more included. When a
/// section lists the largest id there is, the new slide has the lowest one
/// neither lists; when the slide list holds it, there is none.
#[test]
fn slide_ids_pass_the_sections() {
    let stale = r#"<p14:sldId id="258"/><p14:sldId id=" 300 "/>"#;
    for (from, to, want) in [
        (r#"<p14:sldId id="258"/>"#, stale, "301"),
        (r#"<p:sldId id="259""#, r#"<p:sldId id=" 270 ""#, "271"),
        // Past the largest slide id: no slide's.
        (
            r#"<p14:sldId id="258"/>"#,
            r#"<p14:sldId id="258"/><p14:sldId id="2147483648"/>"#,
            "260",
        ),
        (
            r#"<p14:sldId id="258"/>"#,
            r#"<p14:sldId id="258"/><p14:sldId id="260"/><p14:sldId id="2147483647"/>"#,
            "261",
        ),
    ] {
        for op in [ADD, DUPLICATE] {
            let p = after(&[(PRES, from, to)], &[op]).unwrap();
            let pres = text(&p, "/ppt/presentation.xml");
            for entry in ["<p:sldId", "<p14:sldId"] {
                let entry = format!(r#"{entry} id="{want}""#);
                assert_eq!(pres.matches(&entry).count(), 1, "{op}: {entry} in {pres}");
            }
        }
    }
    let last = r#"<p:sldId id="2147483647""#;
    let err = after(&[(PRES, r#"<p:sldId id="259""#, last)], &[ADD]).err();
    let want = "the slide list uses id 2147483647; no slide id above it is left";
    assert!(err.as_ref().is_some_and(|e| e.contains(want)), "{err:?}");
}

/// A copied comment's index is above its author's lastIdx and above every
/// index the author uses in the deck, comments no copy is made of included;
/// with none left the copy is refused.
#[test]
fn comment_indexes_pass_those_in_use() {
    const AUTHORS: &str = "ppt/commentAuthors.xml";
    const COMMENTS: &str = "ppt/comments/comment1.xml";
    let last = r#"lastIdx="1""#;
    for (edits, want) in [
        (vec![(AUTHORS, last, r#"lastIdx="0""#)], "2"),
        (vec![(COMMENTS, r#"idx="1""#, r#"idx="7""#)], "8"),
        (
            vec![(AUTHORS, last, r#"lastIdx="4294967294""#)],
            "4294967295",
        ),
        (vec![(COMMENTS, r#"idx="1""#, r#"idx="4294967296""#)], "2"),
    ] {
        let p = after(&edits, &[DUPLICATE]).unwrap();
        let copy = text(&p, "/ppt/comments/comment2.xml");
        assert!(
            copy.contains(&format!(r#" idx="{want}""#)),
            "{want}: {copy}"
        );
        let authors = text(&p, "/ppt/commentAuthors.xml");
        let raised = format!(r#"lastIdx="{want}""#);
        assert!(authors.contains(&raised), "{raised}: {authors}");
    }
    // Two copies of one plan do not share an index either.
    let p = after(&[(AUTHORS, last, r#"lastIdx="0""#)], &[DUPLICATE; 2]).unwrap();
    let copy = text(&p, "/ppt/comments/comment3.xml");
    assert!(copy.contains(r#" idx="3""#), "{copy}");
    for to in ["4294967295", "9223372036854775807"] {
        let err = after(
            &[(AUTHORS, last, &format!(r#"lastIdx="{to}""#))],
            &[DUPLICATE],
        )
        .err();
        let want = "comment author 0 has no index left for the copied comments";
        assert!(err.as_ref().is_some_and(|e| e.contains(want)), "{err:?}");
    }
}

/// A new slide's file name is no slide's in any folder, nor that of a slide
/// the plan deleted: the address, the file name alone, stays one slide's.
#[test]
fn slide_files_are_free_in_every_folder() {
    // slide4 as /ppt/extra/slide5.xml
    let p = Pkg::open(&slides_with(&[])).unwrap();
    let (slide, rels) = (
        text(&p, "/ppt/slides/slide4.xml"),
        text(&p, "/ppt/slides/_rels/slide4.xml.rels"),
    );
    let types = r#"PartName="/ppt/slides/slide4.xml""#;
    let moved = [
        ("ppt/extra/slide5.xml", "", slide.as_str()),
        ("ppt/extra/_rels/slide5.xml.rels", "", rels.as_str()),
        (
            "ppt/_rels/presentation.xml.rels",
            "slides/slide4.xml",
            "extra/slide5.xml",
        ),
        (
            "[Content_Types].xml",
            types,
            r#"PartName="/ppt/extra/slide5.xml""#,
        ),
        (
            "ppt/slides/_rels/slide3.xml.rels",
            "slide4.xml",
            "slide1.xml",
        ),
    ];
    for op in [ADD, DUPLICATE] {
        let p = after(&moved, &[op, op]).unwrap();
        let mut slides = p.slides();
        slides.sort();
        assert_eq!(
            slides,
            ["slide1", "slide2", "slide3", "slide5", "slide6", "slide7"],
            "{op}"
        );
        let gone = r#"{"op":"slide.delete","at":"slide5"}"#;
        let p = after(&moved, &[gone, op]).unwrap();
        assert!(
            !p.slides().contains(&"slide5".into()),
            "{op}: {:?}",
            p.slides()
        );
    }
}
