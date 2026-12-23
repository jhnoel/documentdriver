//! The scaling gate of pptx: read and each family of operations cost at most
//! linearly more on a slide of four times the shapes or cells, or a deck of
//! four times the slides.
use crate::deck_test as decks;
use crate::laws_properties_test::zipped;
use crate::laws_test::open_read;
use crate::*;
use gostd::Result;
use ooxml_ctypes::{
    self as ctypes,
    CT_APPLICATION_VND_OPENXMLFORMATS_OFFICEDOCUMENT_PRESENTATIONML_SLIDE_XML as SLIDE,
};
use std::fmt::Write as _;

/// Run is an operation to measure.
type Run = Box<dyn Fn() -> Result<()>>;

/// check runs the scaling law of name; test is the calling test.
fn check(test: &str, name: &str, setup: laws::Setup) {
    laws::scales(
        &format!("scaling_test::{test}"),
        &format!("pptx {name}"),
        setup,
    );
}

/// applying is the plan of ops on the deck at path, written to another file,
/// where it must change something.
fn applying(path: String, ops: String) -> Result<Run> {
    let opt = Options {
        out: format!("{}/out.pptx", decks::temp_dir()),
        ..Options::default()
    };
    let plan = format!(r#"{{"ops":[{ops}]}}"#);
    Ok(Box::new(move || {
        let done = run(&path, plan.as_bytes(), &opt)?;
        if done.result.parts.is_empty() {
            Err(gostd::errorf!("the plan changed nothing"))
        } else {
            Ok(())
        }
    }))
}

/// reading is a read of the only slide of the deck at path.
fn reading(path: String) -> Result<Run> {
    Ok(Box::new(move || {
        let (_open, d) = open_read(&path)?;
        pptx_view::json(
            &*d.read_slide("/ppt/slides/slide1.xml")?,
            &pptx_view::Options::default(),
        )
        .map(drop)
    }))
}

/// finding searches the deck at path, ignoring case, and wants texts texts
/// in it.
fn finding(path: String, texts: usize) -> Run {
    Box::new(move || {
        let (_open, d) = open_read(&path)?;
        let find = |query: &str| {
            let req = pptx_model::FindRequest {
                query: query.into(),
                ignore_case: true,
                limit: 0,
            };
            d.find("", &req).matches.len()
        };
        match (find("E"), find("")) {
            (n, all) if n <= all && all == texts => Ok(()),
            (n, all) => Err(gostd::errorf!("{n} of {all} matches, want {texts}")),
        }
    })
}

/// shapes is a deck of one slide with n shapes.
fn shapes(n: usize) -> String {
    decks::deck(&decks::many_shapes(n))
}

/// table is a deck of one slide with a table of n rows of five cells: with
/// fewer cells, what a run costs on any deck hides how the rest grows.
fn table(n: usize) -> String {
    decks::deck(&decks::table_slide(n, 5))
}

/// A slide of n shapes.
#[test]
fn shape_slide() {
    check("shape_slide", "read", &|n| reading(shapes(n)));
    check("shape_slide", "find", &|n| Ok(finding(shapes(n), n)));
    check("shape_slide", "apply object.set", &|n| {
        applying(
            shapes(n),
            format!(r#"{{"op":"object.set","at":"slide1/s{}","rot":15}}"#, n / 2),
        )
    });
}

/// One text of n paragraphs that each match and hold a line break.
#[test]
fn long_text() {
    check("long_text", "find in one text", &|n| {
        let whole = decks::shape(2, "@");
        let (i, j) = (whole.find("<a:p>"), whole.find("</p:txBody>"));
        let para =
            "<a:p><a:r><a:t>one text</a:t></a:r><a:br/><a:r><a:t>more</a:t></a:r></a:p>".repeat(n);
        let shape = format!("{}{para}{}", &whole[..i.unwrap()], &whole[j.unwrap()..]);
        Ok(finding(decks::deck(&decks::slide(&[shape])), 1))
    });
}

/// table_op checks the operation name on a table of n rows; MID in at is its
/// middle row.
fn table_op(test: &str, name: &str, at: &str, fields: &str) {
    check(test, &format!("apply {name} table"), &|n| {
        let at = at.replace("MID", &(n / 2).to_string());
        applying(
            table(n),
            format!(r#"{{"op":"{name}","at":"slide1/s3/{at}"{fields}}}"#),
        )
    });
}

/// A table of n rows: read shows every cell, text.set writes one in the
/// middle, and a row operation copies one row and reads every row's grid.
#[test]
fn table_rows() {
    check("table_rows", "read table", &|n| reading(table(n)));
    check("table_rows", "find table", &|n| {
        Ok(finding(table(n), 5 * n + 1))
    });
    table_op(
        "table_rows",
        "text.set",
        "row:MID/cell:3",
        r#","html":"<p>Changed</p>""#,
    );
    table_op(
        "table_rows",
        "row.insert",
        "row:MID",
        r#","position":"after","count":2"#,
    );
    table_op("table_rows", "row.delete", "row:MID", r#","count":2"#);
}

/// table.add writes the text of n cells, in rows of five.
#[test]
fn table_add() {
    check("table_add", "apply table.add", &|n| {
        let row = r#"["<p>one</p>","<b>two</b>","","four","five"]"#;
        let table = |at: usize| {
            let rows = vec![row; at].join(",");
            format!(r#"{{"op":"table.add","at":"slide1","box":[0,0,400,200],"cells":[{rows}]}}"#)
        };
        let mut ops = vec![table(100); n / 500];
        ops.extend((n % 500 >= 5).then(|| table(n % 500 / 5)));
        applying(shapes(1), ops.join(","))
    });
}

/// object.set of a table's box writes the height of each of n rows.
#[test]
fn table_box() {
    check("table_box", "apply object.set table", &|n| {
        let set = r#"{"op":"object.set","at":"slide1/s3","box":[0,0,500,9000]}"#;
        applying(table(n), set.into())
    });
}

/// A column operation changes a cell in each of n rows.
#[test]
fn table_columns() {
    table_op(
        "table_columns",
        "column.insert",
        "column:3",
        r#","position":"before""#,
    );
    table_op("table_columns", "column.delete", "column:3", "");
}

/// Added is a part of an added slide: its name, content type ("" when an
/// extension's default covers it) and content.
type Added = (String, &'static str, String);

/// grown is the deck at path with slides from to n added: the parts each
/// gives, the first of them the slide, listed in the presentation, its
/// relationships and the content types.
fn grown(path: &str, from: usize, n: usize, each: impl Fn(usize) -> Vec<Added>) -> String {
    let mut parts = laws::parts(path).unwrap();
    let (mut types, mut ids, mut rels) = (String::new(), String::new(), String::new());
    for i in from..=n {
        write!(ids, r#"<p:sldId id="{}" r:id="rIdS{i}"/>"#, 255 + i).unwrap();
        write!(
            rels,
            r#"<Relationship Id="rIdS{i}" Type="{}" Target="slides/slide{i}.xml"/>"#,
            ctypes::REL_SLIDE
        )
        .unwrap();
        for (name, kind, body) in each(i) {
            if !kind.is_empty() {
                write!(
                    types,
                    r#"<Override PartName="{name}" ContentType="{kind}"/>"#
                )
                .unwrap();
            }
            parts.insert(name, body.into_bytes());
        }
    }
    for (name, end, more) in [
        ("/[Content_Types].xml", "</Types>", types),
        ("/ppt/presentation.xml", "</p:sldIdLst>", ids),
        ("/ppt/_rels/presentation.xml.rels", "</Relationships>", rels),
    ] {
        let old = part_text(path, name);
        assert!(old.contains(end), "{name} has no {end}");
        parts.insert(
            name.into(),
            old.replacen(end, &(more + end), 1).into_bytes(),
        );
    }
    zipped(parts)
}

/// part_text is the text of a part of the deck at path.
fn part_text(path: &str, name: &str) -> String {
    String::from_utf8(laws::parts(path).unwrap().remove(name).unwrap()).unwrap()
}

/// many_slides is the minimal deck with n slides, the added ones of one
/// titled shape each on the same layout.
fn many_slides(n: usize) -> String {
    let from = decks::slides();
    let [slide, rels] = [
        "/ppt/slides/slide4.xml",
        "/ppt/slides/_rels/slide4.xml.rels",
    ]
    .map(|name| part_text(&from, name));
    grown(&decks::minimal(), 2, n, |i| {
        vec![
            (format!("/ppt/slides/slide{i}.xml"), SLIDE, slide.clone()),
            (
                format!("/ppt/slides/_rels/slide{i}.xml.rels"),
                "",
                rels.clone(),
            ),
        ]
    })
}

/// noted_slides is the notes deck with n slides, each added one a copy of
/// slide4 with a notes slide of its own, a copy of slide2's.
fn noted_slides(n: usize) -> String {
    let from = decks::notes();
    let [slide, notes] = ["/ppt/slides/slide4.xml", "/ppt/notesSlides/notesSlide1.xml"]
        .map(|name| part_text(&from, name));
    let rels = |targets: [(&str, String); 2]| {
        let [a, b] =
            targets.map(|(kind, target)| format!(r#"Type="{kind}" Target="../{target}.xml""#));
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" {a}/><Relationship Id="rId2" {b}/></Relationships>"#
        )
    };
    grown(&from, 5, n, |i| {
        let k = i + 10;
        let of_slide = rels([
            (ctypes::REL_SLIDE_LAYOUT, "slideLayouts/slideLayout1".into()),
            (
                ctypes::REL_NOTES_SLIDE,
                format!("notesSlides/notesSlide{k}"),
            ),
        ]);
        let of_notes = rels([
            (ctypes::REL_NOTES_MASTER, "notesMasters/notesMaster1".into()),
            (ctypes::REL_SLIDE, format!("slides/slide{i}")),
        ]);
        vec![
            (format!("/ppt/slides/slide{i}.xml"), SLIDE, slide.clone()),
            (format!("/ppt/slides/_rels/slide{i}.xml.rels"), "", of_slide),
            (
                format!("/ppt/notesSlides/notesSlide{k}.xml"),
                ctypes::CT_PRESENTATIONML_NOTES_SLIDE,
                notes.clone(),
            ),
            (
                format!("/ppt/notesSlides/_rels/notesSlide{k}.xml.rels"),
                "",
                of_notes,
            ),
        ]
    })
}

/// slide_op checks the operation name on a deck of n slides; END and MID in
/// fields are the numbers of its last and middle slide.
fn slide_op(test: &str, name: &str, fields: &str) {
    check(test, &format!("apply {name}"), &|n| {
        let fields = fields
            .replace("END", &n.to_string())
            .replace("MID", &(n / 2).to_string());
        applying(many_slides(n), format!(r#"{{"op":"{name}",{fields}}}"#))
    });
}

/// Slides removed and moved among n.
#[test]
fn slide_order() {
    slide_op("slide_order", "slide.delete", r#""at":"slide1""#);
    slide_op(
        "slide_order",
        "slide.reorder",
        r#""at":"slideEND","to":"slide1","position":"before""#,
    );
}

/// Slides made among n.
#[test]
fn slide_made() {
    slide_op("slide_made", "slide.duplicate", r#""at":"slideEND""#);
    slide_op(
        "slide_made",
        "slide.add",
        r#""layout":"slideLayout1","to":"slideMID","position":"after""#,
    );
}

/// The deck summary of n slides with notes; notes made for slide1, which has
/// none, and changed on the last slide; and core properties added, which
/// change only the package, whatever the deck holds.
#[test]
fn notes_and_properties() {
    check("notes_and_properties", "read slide list with notes", &|n| {
        let path = noted_slides(n);
        Ok(Box::new(move || {
            let (_open, d) = open_read(&path)?;
            let ((layouts, mut notes), (props, more)) = (d.layouts(), d.properties());
            notes.extend(more);
            pptx_view::slide_list(&d.list()?, &layouts, &props, &notes, "").map(drop)
        }))
    });
    check(
        "notes_and_properties",
        "apply slide.set_speaker_notes",
        &|n| {
            let set = |slide: usize, html: &str| {
                format!(
                    r#"{{"op":"slide.set_speaker_notes","at":"slide{slide}","html":"<p>{html}</p>"}}"#
                )
            };
            applying(
                noted_slides(n),
                [set(1, "New"), set(n, "Changed")].join(","),
            )
        },
    );
    slide_op(
        "notes_and_properties",
        "document.set_properties",
        r#""title":"Scaled","creator":"Law""#,
    );
}

/// check_both is check with the law of the time taken.
fn check_both(test: &str, name: &str, setup: laws::Setup) {
    check(test, name, setup);
    laws::time_scales(
        &format!("scaling_test::{test}"),
        &format!("pptx {name} time"),
        setup,
    );
}

/// A slide of n placeholders, each of which inherits from one of the n of
/// its layout.
#[test]
fn placeholders() {
    check_both("placeholders", "read placeholders", &|n| {
        let shape = |i: usize| {
            format!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="{}" name="p"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="{}"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>"#,
                i + 2,
                i + 10
            )
        };
        let slide = decks::slide(&(0..n).map(shape).collect::<Vec<_>>());
        let layout = slide
            .replace("</p:sld>", "</p:sldLayout>")
            .replace("<p:sld ", "<p:sldLayout ");
        reading(decks::minimal_with(&[
            ("ppt/slides/slide1.xml", slide.as_bytes()),
            ("ppt/slideLayouts/slideLayout1.xml", layout.as_bytes()),
        ]))
    });
}

/// A group made of the n objects of a slide, and a group of n dissolved and
/// copied.
#[test]
fn group_members() {
    let boxes = |n: usize| -> Vec<String> { (3..n + 3).map(|id| decks::shape(id, "")).collect() };
    let group = move |n: usize| {
        format!(
            r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="5486400" cy="1828800"/><a:chOff x="0" y="0"/><a:chExt cx="2743200" cy="914400"/></a:xfrm></p:grpSpPr>{}</p:grpSp>"#,
            boxes(n).concat()
        )
    };
    let on = |objects: &[String], op: String| applying(decks::deck(&decks::slide(objects)), op);
    check_both("group_members", "apply object.group", &move |n| {
        let at: Vec<String> = (3..n + 3).map(|id| format!(r#""slide1/s{id}""#)).collect();
        on(
            &boxes(n),
            format!(
                r#"{{"op":"object.group","at":[{}],"name":"g"}}"#,
                at.join(",")
            ),
        )
    });
    for (name, fields) in [
        ("object.ungroup", ""),
        ("object.duplicate", r#","as":"copy""#),
    ] {
        check_both(
            "group_members",
            &format!("apply {name} of a group"),
            &move |n| {
                on(
                    &[group(n)],
                    format!(r#"{{"op":"{name}","at":"slide1/s2"{fields}}}"#),
                )
            },
        );
    }
}

/// n adjust values set, new ones and then those.
#[test]
fn adjustments() {
    check_both("adjustments", "apply object.set adj", &|n| {
        let set = |add: usize| {
            let adj: Vec<String> = (0..n).map(|i| format!(r#""g{i}":{}"#, i + add)).collect();
            format!(
                r#"{{"op":"object.set","at":"slide1/s3","adj":{{{}}}}}"#,
                adj.join(",")
            )
        };
        applying(
            decks::deck(&decks::slide(&[decks::shape(3, "")])),
            [set(0), set(1)].join(","),
        )
    });
}

/// A text of n paragraphs or links, html with its number for N, given to a
/// shape.
fn new_text(test: &str, name: &str, html: &str) {
    check_both(test, &format!("apply text.set {name}"), &|n| {
        let html: String = (0..n).map(|i| html.replace('N', &i.to_string())).collect();
        applying(
            decks::deck(&decks::slide(&[decks::shape(3, "Old")])),
            format!(r#"{{"op":"text.set","at":"slide1/s3","html":"{html}"}}"#),
        )
    });
}

#[test]
fn new_paragraphs() {
    new_text("new_paragraphs", "paragraphs", "<p>a N</p>");
}

#[test]
fn new_links() {
    let link = r#"<p><a href='https://example.com/N'>a N</a></p>"#;
    new_text("new_links", "links", link);
}

/// A text replaced through the whole deck: on many slides with notes, and in
/// the many cells of one table.
#[test]
fn replace_document() {
    let whole = |find: &str| {
        format!(
            r#"{{"op":"text.replace","at":"document","select":"{find}","with":"zz","all":true}}"#
        )
    };
    check(
        "replace_document",
        "apply text.replace document notes",
        &|n| applying(noted_slides(n), whole("e")),
    );
    check_both(
        "replace_document",
        "apply text.replace document table",
        &|n| applying(decks::deck(&decks::table_slide(n, 3)), whole("r")),
    );
}

/// The n matches in one run replaced.
#[test]
fn replace_all() {
    check_both("replace_all", "apply text.replace all", &|n| {
        applying(
            decks::deck(&decks::slide(&[decks::shape(3, &"one two ".repeat(n))])),
            r#"{"op":"text.replace","at":"slide1/s3","select":"two","with":"three","all":true}"#
                .into(),
        )
    });
}
