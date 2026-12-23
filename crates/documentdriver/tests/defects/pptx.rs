//! Decks whose slides, notes and relationships have defects.
use crate::deck_test::{minimal_with, notes as notes_deck, slide, slides};
use crate::files::*;
use crate::testdeck_test::temp_file;
use gostd::json::{self, Value};

/// SLIDE is the part the tests below break: slide2 of the slides deck.
const SLIDE: &str = "ppt/slides/slide2.xml";
const REORDER: &str = r#"{"op":"slide.reorder","at":"slide2","to":"slide4","position":"after"}"#;
const MOVE: &str = r#"{"op":"object.move","at":"slide2/s2","dx":1,"dy":0}"#;
const TITLE: &str = r#"{"op":"document.set_properties","title":"T"}"#;

/// plan is the path of a plan of the one operation op.
fn plan(op: &str) -> String {
    temp_file("plan.json", format!(r#"{{"ops":[{op}]}}"#).as_bytes())
}

/// read is what read says of the deck: its slides ("slideN@index") and its
/// notes.
fn read(what: &str, deck: &str) -> (String, Vec<(String, String)>) {
    let text = ok(what, &["pptx", "read", deck]);
    let v = json::parse(text.as_bytes()).unwrap();
    let list = v.get("slides").and_then(Value::as_array).unwrap();
    let list: Vec<String> = list
        .iter()
        .map(|s| {
            format!(
                "{}@{}",
                field(s, "id"),
                s.get("index").and_then(Value::as_f64).unwrap()
            )
        })
        .collect();
    (list.join(","), notes(&text))
}

/// noted fails unless a note at says text.
fn noted(what: &str, notes: &[(String, String)], at: &str, text: &str) {
    assert!(
        notes.iter().any(|n| n.0 == at && n.1.contains(text)),
        "{what}: no note at {at} says {text:?}: {notes:?}"
    );
}

/// A deck with a damaged slide member is read with its other slides, at
/// their index, and a note. The slide itself is unreadable_target, except
/// to an operation that needs none of its XML, and an edit elsewhere keeps
/// the damage.
#[test]
fn damaged_slide_member() {
    let unreadable = format!("{SLIDE} cannot be read");
    for how in [Damage::Checksum, Damage::Header] {
        let (what, deck) = (format!("{how:?}"), damaged(&slides(), SLIDE, how));
        let (list, notes) = read(&what, &deck);
        assert_eq!(list, "slide1@1,slide3@3,slide4@4", "{what}");
        noted(&what, &notes, "slide2", &unreadable);

        let e = fails(&what, &["pptx", "read", &deck, "--slide", "slide2"]);
        assert!(
            e.code == "unreadable_target" && e.path == "--slide" && e.detail.contains(SLIDE),
            "{what}: {e:?}"
        );
        let e = fails(&what, &["pptx", "apply", &deck, &plan(MOVE), "--dry-run"]);
        assert!(
            e.code == "unreadable_target"
                && e.path == "ops[0].at"
                && (e.message + &e.detail).contains(SLIDE),
            "{what}"
        );
        if how == Damage::Checksum {
            let done = ok(
                &what,
                &["pptx", "apply", &deck, &plan(REORDER), "--dry-run"],
            );
            assert!(
                done.contains(r#"{"id":"slide2","index":4,"part":"/ppt/slides/slide2.xml"}"#),
                "{what}: {done}"
            );
            let out = temp_file("out.pptx", b"");
            ok(&what, &["pptx", "apply", &deck, &plan(TITLE), "-o", &out]);
            noted(&what, &read(&what, &out).1, "slide2", &unreadable);
        }
    }
}

/// A slide whose part is not in the package is left out of read with a
/// note, not silently.
#[test]
fn missing_slide_part() {
    let (list, notes) = read("missing", &changed(&slides(), &[(SLIDE, None)]));
    assert_eq!(list, "slide1@1,slide3@2,slide4@3");
    noted(
        "missing",
        &notes,
        "slide2",
        &format!("{SLIDE} is not in the package"),
    );
}

/// A slide whose notes cannot be copied is refused at the operation, not at
/// the save.
#[test]
fn duplicate_with_malformed_notes() {
    const NOTES: &str = "ppt/notesSlides/notesSlide1.xml";
    let deck = changed(&slides(), &[(NOTES, Some("<p:notes>\n<p:cSld"))]);
    let e = fails(
        "notes",
        &[
            "pptx",
            "apply",
            &deck,
            &plan(r#"{"op":"slide.duplicate","at":"slide2"}"#),
            "--dry-run",
        ],
    );
    assert!(
        e.code == "unreadable_target" && e.path == "ops[0].at",
        "{e:?}"
    );
    assert!(
        format!("{} {}", e.message, e.detail).contains(&format!("{NOTES} is not well-formed XML")),
        "{e:?}"
    );
}

/// Reordering a slide that is not well formed needs none of its XML and
/// applies; moving an object of it is refused, naming the part and line.
#[test]
fn malformed_slide() {
    let deck = changed(&slides(), &[(SLIDE, Some("<p:sld>\n<p:cSld"))]);
    ok(
        "reorder",
        &["pptx", "apply", &deck, &plan(REORDER), "--dry-run"],
    );
    let e = fails("move", &["pptx", "apply", &deck, &plan(MOVE), "--dry-run"]);
    assert!(
        e.code == "unreadable_target" && e.path == "ops[0].at",
        "{e:?}"
    );
    assert!(
        e.detail
            .contains(&format!("{SLIDE} is not well-formed XML (line 2: ")),
        "{e:?}"
    );
}

/// Without a content types stream, only the operations that must register a
/// part are refused.
#[test]
fn no_content_types() {
    let deck = changed(&slides(), &[("[Content_Types].xml", None)]);
    let (list, notes) = read("no types", &deck);
    assert_eq!(list.split(',').count(), 4, "{list}");
    noted(
        "no types",
        &notes,
        "[Content_Types].xml",
        "no content types stream",
    );
    for op in [MOVE, REORDER] {
        ok(op, &["pptx", "apply", &deck, &plan(op), "--dry-run"]);
    }
    for (op, path) in [
        (r#"{"op":"slide.duplicate","at":"slide3"}"#, "ops[0].at"),
        (TITLE, "ops[0]"),
    ] {
        let e = fails(op, &["pptx", "apply", &deck, &plan(op), "--dry-run"]);
        assert!(
            e.code == "unreadable_target" && e.path == path && e.detail.contains("content types"),
            "{op}: {e:?}"
        );
    }
}

/// Speaker notes need the slide's relationships and its notes slide, not the
/// slide's own XML: on a slide that is not well formed they are written, to
/// the notes slide it has or to a new one, and changed shows what can be
/// derived. Without readable relationships they are refused.
#[test]
fn notes_of_a_malformed_slide() {
    const CUT: Option<&str> = Some("<p:sld>\n<p:cSld");
    let apply = |slide: &str, deck: &str, out: &str| {
        let op = plan(&format!(
            r#"{{"op":"slide.set_speaker_notes","at":"{slide}","html":"<p>Said aloud</p>"}}"#
        ));
        ["pptx", "apply", deck, &op, "-o", out, "--changed", "full"].map(String::from)
    };
    let made = [
        "/[Content_Types].xml",
        "/ppt/notesSlides/_rels/notesSlide4.xml.rels",
        "/ppt/notesSlides/notesSlide4.xml",
        "/ppt/slides/_rels/slide1.xml.rels",
    ];
    for (n, wrote, notes) in [
        (2, &["/ppt/notesSlides/notesSlide1.xml"][..], 0),
        (1, &made[..], 2),
    ] {
        let (slide, part, out) = (
            format!("slide{n}"),
            format!("ppt/slides/slide{n}.xml"),
            temp_file("out.pptx", b""),
        );
        let args = apply(&slide, &changed(&notes_deck(), &[(&part, CUT)]), &out);
        let done = ok(&slide, &args.each_ref().map(|a| a.as_str()));
        let members = json::raw_object(&json::compact(done.as_bytes()).unwrap()).unwrap();
        let want = format!(r#"[{{"id":"{slide}","index":{n},"part":"/{part}"}}]"#);
        assert_eq!(members["changed"].as_str(), want);
        assert_eq!(members["parts"].as_str(), json::to_string(wrote).unwrap());
        let text = String::from_utf8(parts(&out).remove(&wrote[notes][1..]).unwrap()).unwrap();
        assert!(text.contains("Said aloud"), "{slide}: {text}");
    }
    let deck = changed(
        &notes_deck(),
        &[
            (SLIDE, CUT),
            (
                "ppt/slides/_rels/slide2.xml.rels",
                Some("<Relationships>\n<Rel"),
            ),
        ],
    );
    let args = apply("slide2", &deck, "never.pptx");
    let e = fails("no relationships", &args.each_ref().map(|a| a.as_str()));
    assert!(
        e.code == "unreadable_target"
            && e.path == "ops[0].at"
            && e.detail.contains("slide2.xml.rels"),
        "{e:?}"
    );
}

/// A deck whose master or layout is not well formed is read with notes that
/// name the part and the line.
#[test]
fn unreadable_master_and_layout() {
    for part in [
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/slideLayouts/slideLayout1.xml",
    ] {
        let deck = minimal_with(&[(part, b"<a>\n&bad;</a>")]);
        for args in [
            &["pptx", "read", &deck][..],
            &["pptx", "read", &deck, "--slide", "slide1"],
        ] {
            let text = ok(part, args);
            assert!(
                text.contains(&format!("{part} is not well-formed XML (line 2: ")),
                "{args:?}: {text}"
            );
        }
    }
}

/// A new path on a shape of no width, whose old path has one, stores 0 for
/// the coordinates across the shape.
#[test]
fn path_on_a_shape_of_no_width() {
    let line = concat!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="line"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="1270000"/></a:xfrm>"#,
        r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="100" h="100">"#,
        r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="0" y="100"/></a:lnTo></a:path></a:pathLst></a:custGeom></p:spPr></p:sp>"#,
    );
    const PART: &str = "ppt/slides/slide1.xml";
    let deck = minimal_with(&[(PART, slide(&[line.into()]).as_bytes())]);
    let out = temp_file("out.pptx", b"");
    let set = plan(r#"{"op":"object.set","at":"slide1/s2","path":"M0 0 L0 50"}"#);
    ok("path", &["pptx", "apply", &deck, &set, "-o", &out]);
    let got = String::from_utf8(parts(&out).remove(PART).unwrap()).unwrap();
    let want = concat!(
        r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo>"#,
        r#"<a:lnTo><a:pt x="0" y="50"/></a:lnTo>"#
    );
    assert!(got.contains(want), "{got}");
}

/// A deck whose main part has no relationships, or ones that cannot be
/// read, is an invalid document to every command, naming the file: no slide
/// it lists can be found.
#[test]
fn main_part_without_relationships() {
    const RELS: &str = "ppt/_rels/presentation.xml.rels";
    for (what, data) in [("missing", None), ("cut", Some("<Relationships"))] {
        let deck = changed(&slides(), &[(RELS, data)]);
        let plan = plan(MOVE);
        for args in [
            &["pptx", "read", &deck][..],
            &["pptx", "read", &deck, "--slide", "slide2"],
            &["pptx", "find", &deck, "a"],
            &["pptx", "apply", &deck, &plan, "--dry-run"],
        ] {
            let e = fails(what, args);
            let said = e.message + &e.detail;
            assert!(
                e.code == "invalid_document" && said.contains(RELS),
                "{what} {args:?}: {} {said}",
                e.code
            );
        }
    }
}
