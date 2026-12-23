//! The fixture decks of Go's testdeck and pptxtest packages that opc's own
//! tests do not need: the minimal deck with parts replaced, the decks of the
//! slide operations, and small slides built from markup. The table markup
//! follows what PowerPoint writes for an inserted table.
pub(crate) use crate::testdeck_test::*;

/// SLIDE_OPEN and SLIDE_CLOSE wrap a slide's objects: a p:sld with the
/// minimal deck's namespaces and an empty group frame.
const SLIDE_OPEN: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#,
    r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#,
);
const SLIDE_CLOSE: &str =
    "</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>";

/// put replaces the member named name, or adds it with method.
fn put(ms: &mut Vec<Member>, name: &str, data: Vec<u8>, method: u16) {
    match ms.iter_mut().find(|m| m.name == name) {
        Some(m) => m.data = data,
        None => ms.push(Member {
            name: name.into(),
            data,
            method,
        }),
    }
}

/// overlaid puts the hand-written overlays testdata/decks/<name> over ms.
fn overlaid(mut ms: Vec<Member>, names: &[&str]) -> Vec<Member> {
    for m in names.iter().flat_map(|name| read_deck(name)) {
        put(&mut ms, &m.name, m.data, m.method);
    }
    ms
}

/// slides_members are the members of the slides deck, its images last.
fn slides_members() -> Vec<Member> {
    let mut ms = overlaid(read_deck("minimal"), &["slides"]);
    let image = png();
    put(
        &mut ms,
        "ppt/media/image2.png",
        image.data.clone(),
        image.method,
    );
    ms.push(image);
    ms
}

/// minimal_with is the minimal deck with the members named in over replaced
/// or added.
pub(crate) fn minimal_with(over: &[(&str, &[u8])]) -> String {
    let mut ms = read_deck("minimal");
    ms.push(png());
    for (name, data) in over {
        put(&mut ms, name, data.to_vec(), gostd::zip::STORE);
    }
    write("minimal.pptx", &ms, false, "")
}

/// slides is the deck of the slide operations: four slides in three
/// sections, a custom show, and on slide2 a notes slide, a comment, tags and
/// two pictures (image2.png only it uses); slide3 has a shape whose click
/// jumps to slide4.
pub(crate) fn slides() -> String {
    write("slides.pptx", &slides_members(), false, "")
}

/// slides_with is slides with, in the member named by each edit, the text
/// from replaced by to; a member the deck lacks is added, holding to.
pub(crate) fn slides_with(edits: &[(&str, &str, &str)]) -> String {
    let mut ms = slides_members();
    for (name, from, to) in edits {
        let data = match ms.iter().find(|m| m.name == *name) {
            Some(m) => {
                let text = String::from_utf8(m.data.clone()).unwrap();
                assert!(text.contains(from), "{name} has no {from}");
                text.replace(from, to)
            }
            None => to.to_string(),
        };
        put(&mut ms, name, data.into_bytes(), gostd::zip::STORE);
    }
    write("slides-with.pptx", &ms, false, "")
}

/// slides_chart is slides with a column chart on slide4, whose data is an
/// embedded workbook, and creation ids on its objects.
pub(crate) fn slides_chart() -> String {
    let mut ms = overlaid(slides_members(), &["slides-chart"]);
    let book = std::fs::read(write("book.xlsx", &read_deck("chartbook"), false, "")).unwrap();
    put(
        &mut ms,
        "ppt/embeddings/Microsoft_Excel_Worksheet.xlsx",
        book,
        gostd::zip::STORE,
    );
    write("slides-chart.pptx", &ms, false, "")
}

/// slides_folded is slides with slide1, slide2 and slide3 folded to their
/// titles in outline view, as the view properties part lists them.
pub(crate) fn slides_folded() -> String {
    write(
        "slides-folded.pptx",
        &overlaid(slides_members(), &["slides-folded"]),
        false,
        "",
    )
}

/// slides_layouts is slides with two more layouts, "Title and Content" and
/// "Picture with Caption", and a master with their placeholders.
pub(crate) fn slides_layouts() -> String {
    write(
        "slides-layouts.pptx",
        &overlaid(slides_members(), &["slides-layouts"]),
        false,
        "",
    )
}

/// notes is slides with speaker notes on slide2, and on slide3 a notes slide
/// with no body placeholder; slide1 and slide4 have no notes slide.
pub(crate) fn notes() -> String {
    write(
        "notes.pptx",
        &overlaid(slides_members(), &["notes"]),
        false,
        "",
    )
}

/// slide is a slide holding the objects' markup, in paint order.
pub(crate) fn slide(objects: &[String]) -> String {
    format!("{SLIDE_OPEN}{}{SLIDE_CLOSE}", objects.concat())
}

/// deck is a new minimal deck whose only slide is slide.
pub(crate) fn deck(slide: &str) -> String {
    minimal_with(&[("ppt/slides/slide1.xml", slide.as_bytes())])
}

/// many_shapes is a slide of n text shapes in a grid, ids 2 to n+1.
pub(crate) fn many_shapes(n: usize) -> String {
    let shape = |i: usize| {
        let (id, x, y) = (i + 2, 12700 * (i % 100), 12700 * (i / 100));
        format!(
            concat!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="s{id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>"#,
                r#"<p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="914400" cy="457200"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>"#,
                r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" b="1"/><a:t>Shape {id}</a:t></a:r><a:r><a:t> with text</a:t></a:r></a:p></p:txBody></p:sp>"#,
            ),
            id = id,
            x = x,
            y = y
        )
    };
    slide(&(0..n).map(shape).collect::<Vec<_>>())
}

/// shape is a rectangle with id and one paragraph of text.
pub(crate) fn shape(id: usize, text: &str) -> String {
    format!(
        concat!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Shape {id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>"#,
            r#"<p:spPr><a:xfrm><a:off x="457200" y="457200"/><a:ext cx="2286000" cy="457200"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>"#,
            r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>"#,
        ),
        id = id,
        text = text
    )
}

/// table_frame is a table frame with id whose a:tbl content is tbl.
pub(crate) fn table_frame(id: usize, tbl: &str) -> String {
    format!(
        concat!(
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Table {id}"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>"#,
            r#"<p:xfrm><a:off x="914400" y="1371600"/><a:ext cx="6096000" cy="1112520"/></p:xfrm>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl>{tbl}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#,
        ),
        id = id,
        tbl = tbl
    )
}

/// TBL_PR is the a:tblPr PowerPoint writes for a new table.
pub(crate) const TBL_PR: &str = r#"<a:tblPr firstRow="1" bandRow="1"><a:tableStyleId>{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}</a:tableStyleId></a:tblPr>"#;

/// grid is an a:tblGrid of n columns, each 160 pt wide.
pub(crate) fn grid(n: usize) -> String {
    format!(
        "<a:tblGrid>{}</a:tblGrid>",
        r#"<a:gridCol w="2032000"/>"#.repeat(n)
    )
}

/// cell is an a:tc with attrs (` gridSpan="2"`, or "") and one paragraph.
pub(crate) fn cell(attrs: &str, text: &str) -> String {
    format!(
        r#"<a:tc{attrs}><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" dirty="0"/><a:t>{text}</a:t></a:r><a:endParaRPr lang="en-US" dirty="0"/></a:p></a:txBody><a:tcPr/></a:tc>"#
    )
}

/// empty_cell is an a:tc with attrs and an empty text body.
pub(crate) fn empty_cell(attrs: &str) -> String {
    format!(
        r#"<a:tc{attrs}><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-US" dirty="0"/></a:p></a:txBody><a:tcPr/></a:tc>"#
    )
}

/// row is an a:tr of height 29.2 pt holding cells.
pub(crate) fn row(cells: &[String]) -> String {
    format!(r#"<a:tr h="370840">{}</a:tr>"#, cells.concat())
}

/// table_slide is a slide with a shape s2 ("Title") and a table frame s3 of
/// rows by cols cells, cell (r, c) holding "r<r>c<c>" (1-based).
pub(crate) fn table_slide(rows: usize, cols: usize) -> String {
    let line = |r: usize| {
        row(&(1..=cols)
            .map(|c| cell("", &format!("r{r}c{c}")))
            .collect::<Vec<_>>())
    };
    let tbl = format!(
        "{TBL_PR}{}{}",
        grid(cols),
        (1..=rows).map(line).collect::<String>()
    );
    slide(&[shape(2, "Title"), table_frame(3, &tbl)])
}

/// merged_table_slide is a slide with a shape s2 and a 3 by 3 table s3: row
/// 1 cell 1 spans two columns, row 2 cell 3 spans two rows, row 3 cell 1 is
/// empty and row 3 cell 2 has no text body.
pub(crate) fn merged_table_slide() -> String {
    let rows = [
        row(&[
            cell(r#" gridSpan="2""#, "Wide"),
            empty_cell(r#" hMerge="1""#),
            cell("", "r1c3"),
        ]),
        row(&[
            cell("", "r2c1"),
            cell("", "r2c2"),
            cell(r#" rowSpan="2""#, "Tall"),
        ]),
        row(&[
            empty_cell(""),
            "<a:tc><a:tcPr/></a:tc>".into(),
            empty_cell(r#" vMerge="1""#),
        ]),
    ];
    slide(&[
        shape(2, "Title"),
        table_frame(3, &format!("{TBL_PR}{}{}", grid(3), rows.concat())),
    ])
}
