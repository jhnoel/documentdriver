//! What read leaves out of a run's direct formatting (docx_view::redundant).

use crate::*;

const STYLES: &str = concat!(
    r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:asciiTheme="minorHAnsi"/><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>"#,
    r#"<w:style w:type="paragraph" w:default="1" w:styleId="N"><w:rPr><w:rFonts w:ascii="Arial"/></w:rPr></w:style>"#,
    r#"<w:style w:type="paragraph" w:styleId="H"><w:basedOn w:val="N"/><w:rPr><w:b/><w:color w:val="112233"/></w:rPr></w:style>"#,
    r#"<w:style w:type="paragraph" w:styleId="T"><w:rPr><w:rFonts w:asciiTheme="minorHAnsi"/><w:color w:val="auto"/></w:rPr></w:style>"#,
    r#"<w:style w:type="character" w:styleId="C"><w:rPr><w:b/></w:rPr></w:style>"#,
    r#"<w:style w:type="table" w:styleId="G"><w:tblStylePr w:type="firstRow"><w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr></w:tblStylePr></w:style>"#
);

/// markup is what read shows of a body.
fn markup(body: &str) -> String {
    let w = docx_model::NSW;
    let styles = format!(r#"<w:styles xmlns:w="{w}">{STYLES}</w:styles>"#);
    let b = testdoc::doc(body, &[("word/styles.xml", &styles)]);
    let res = read(&b, "document", "", &Options::default()).unwrap();
    let markup = res.value.get("markup").and_then(|m| m.as_str());
    markup.unwrap().to_string()
}

/// shown is the markup of a paragraph of style (none when "") that
/// holds a run with properties rpr and a run with none, inside wrap.
fn shown(style: &str, rpr: &str, ppr: &str, wrap: [&str; 2]) -> String {
    let style = match style {
        "" => String::new(),
        s => format!(r#"<w:pStyle w:val="{s}"/>"#),
    };
    let html = markup(&format!(
        "{}<w:p><w:pPr>{style}{ppr}</w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t>x</w:t></w:r><w:r><w:t>y</w:t></w:r></w:p>{}",
        wrap[0], wrap[1]
    ));
    let from = html.find("<p").unwrap();
    let html = &html[from..];
    let from = html.find('>').unwrap() + 1;
    html[from..html.find("y</p>").unwrap()].to_string()
}

#[test]
fn what_the_style_gives_is_left_out() {
    let none = ["", ""];
    for (style, rpr) in [
        ("", r#"<w:rFonts w:ascii="Arial"/><w:sz w:val="22"/>"#),
        ("", r#"<w:color w:val="000000"/>"#),
        ("", r#"<w:b w:val="0"/><w:u w:val="none"/>"#),
        ("H", r#"<w:b/><w:color w:val="112233"/>"#),
    ] {
        assert_eq!(shown(style, rpr, "", none), "x", "{style} {rpr}");
    }
    for (style, rpr, want) in [
        ("", r#"<w:color w:val="FF0000"/>"#, "color:#FF0000;"),
        ("", r#"<w:sz w:val="24"/>"#, "font-size:12pt;"),
        ("H", r#"<w:color w:val="000000"/>"#, "color:#000000;"),
        ("H", r#"<w:b w:val="0"/>"#, "font-weight:normal;"),
        // The font and colour in effect are not known.
        ("T", r#"<w:rFonts w:ascii="Arial"/>"#, "font-family:Arial;"),
        ("T", r#"<w:color w:val="000000"/>"#, "color:#000000;"),
        // Beside a theme font the name is not the one in effect.
        (
            "T",
            r#"<w:rFonts w:asciiTheme="minorHAnsi" w:ascii="Arial"/>"#,
            "font-family:Arial;",
        ),
        // A character style's toggle combines with the paragraph's.
        ("H", r#"<w:rStyle w:val="C"/><w:b/>"#, "<b>"),
        // What was there before a tracked change is told by what is there.
        (
            "",
            r#"<w:sz w:val="22"/><w:rPrChange w:id="1" w:author="A"><w:rPr/></w:rPrChange>"#,
            "font-size:11pt;",
        ),
    ] {
        let got = shown(style, rpr, "", none);
        assert!(got.contains(want), "{style} {rpr}: {got}");
    }
}

#[test]
fn black_stays_where_automatic_text_may_not_be_black() {
    let black = r#"<w:color w:val="000000"/>"#;
    let shd = r#"<w:shd w:val="clear" w:color="auto" w:fill="1F3864"/>"#;
    let cell = |pr: &str, tc: &str| {
        format!("<w:tbl><w:tblPr>{pr}</w:tblPr><w:tr><w:tc><w:tcPr>{tc}</w:tcPr>")
    };
    let end = "</w:tc></w:tr></w:tbl>";
    assert_eq!(shown("", black, "", [&cell("", ""), end]), "x");
    for (ppr, before, after) in [
        (shd, String::new(), ""),
        ("", cell("", shd), end),
        ("", cell(shd, ""), end),
        ("", cell(r#"<w:tblStyle w:val="G"/>"#, ""), end),
    ] {
        let got = shown("", black, ppr, [&before, after]);
        assert!(got.contains("color:#000000;"), "{before}: {got}");
    }
    let bold = shown(
        "",
        r#"<w:b w:val="0"/>"#,
        "",
        [&cell(r#"<w:tblStyle w:val="G"/>"#, ""), end],
    );
    assert!(bold.contains("font-weight:normal;"), "{bold}");
}
