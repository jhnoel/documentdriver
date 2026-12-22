//! The decks of Go's testdeck package, built from the XML under
//! testdata/decks.
use gostd::flate;
use gostd::hash::crc32;
use gostd::zip::{DEFLATE, FileHeader, STORE, Writer};
use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// A small PNG image.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x02\x00\x00\x00\x02\x08\x06\x00\x00\x00r\xb6\r$\
\x00\x00\x00\x1fIDATx\x9c\x00\x12\x00\xed\xff\x02Dr\xc4\xff\x00\x00\x00\x00\x00\x00\x00\x00\x00\xed}1\xff\
\x03\x00+\xd4\x05\x16qme\xb6\x00\x00\x00\x00IEND\xaeB`\x82";

/// 1980-01-02 00:00 UTC.
const QUIRKY_TIME: i64 = 315_619_200;

pub struct Member {
    pub name: String,
    pub data: Vec<u8>,
    pub method: u16,
}

thread_local!(static DIRS: RefCell<Vec<gostd::os::TempDir>> = RefCell::default());

/// A new temporary directory, removed when the test's thread ends.
pub fn temp_dir() -> String {
    let dir = gostd::os::mkdir_temp("opctest").unwrap();
    let path = dir.path().to_string();
    DIRS.with_borrow_mut(|d| d.push(dir));
    path
}

/// The path of a new file name in a new temporary directory.
pub fn temp_file(name: &str, b: &[u8]) -> String {
    let path = format!("{}/{name}", temp_dir());
    fs::write(&path, b).unwrap();
    path
}

/// The repository's testdata directory.
pub fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}

/// The hand-written minimal deck laid out the way PowerPoint does: content
/// types first, sizes in the local headers, no data descriptors, 1980
/// timestamps.
pub fn minimal() -> String {
    let mut ms = read_deck("minimal");
    ms.push(png());
    write("minimal.pptx", &ms, false, "")
}

/// A deck whose XML exercises tokenizer edge cases and whose zip uses data
/// descriptors, extended timestamps, a directory entry and a comment.
pub fn quirky() -> String {
    let mut ms = read_deck("minimal");
    for m in &mut ms {
        match m.name.as_str() {
            "ppt/slides/slide1.xml" => m.data = QUIRKY_SLIDE.into(),
            "ppt/slideLayouts/slideLayout1.xml" => {
                let name = "Layout &amp; name ".repeat((1 << 17) / 18 + 1);
                m.data = QUIRKY_LAYOUT.replace("@LONG@", &name).into();
            }
            _ => {}
        }
    }
    ms.push(png());
    ms.push(Member {
        name: "customXml/item1.xml".into(),
        data: CUSTOM_XML.into(),
        method: STORE,
    });
    write("quirky.pptx", &ms, true, "fixture comment")
}

/// The minimal deck with its slide, layout and master replaced by the
/// diagram fixture.
pub fn diagram() -> String {
    let mut ms = read_deck("minimal");
    for over in read_deck("diagram") {
        if let Some(m) = ms.iter_mut().find(|m| m.name == over.name) {
            m.data = over.data;
        }
    }
    ms.push(png());
    write("diagram.pptx", &ms, false, "")
}

/// Every committed fixture deck, by name.
pub fn all() -> Vec<(&'static str, String)> {
    let soffice = fs::read(testdata().join("soffice/diagram.pptx")).unwrap();
    vec![
        ("minimal", minimal()),
        ("quirky", quirky()),
        ("soffice", temp_file("diagram.pptx", &soffice)),
        ("diagram", diagram()),
    ]
}

pub fn png() -> Member {
    Member {
        name: "ppt/media/image1.png".into(),
        data: PNG.into(),
        method: STORE,
    }
}

pub fn read_deck(name: &str) -> Vec<Member> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<Member>) {
        for e in fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let name = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/");
                out.push(Member {
                    name,
                    data: fs::read(&path).unwrap(),
                    method: DEFLATE,
                });
            }
        }
    }
    let dir = testdata().join("decks").join(name);
    let mut ms = Vec::new();
    walk(&dir, &dir, &mut ms);
    ms.sort_by_key(|m| (m.name != "[Content_Types].xml", m.name.clone()));
    ms
}

pub fn write(name: &str, ms: &[Member], quirky: bool, comment: &str) -> String {
    let mut zw = Writer::new(Vec::new());
    let quirky_header = |name: &str, method| FileHeader {
        name: name.into(),
        method,
        modified: Some(QUIRKY_TIME),
        ..Default::default()
    };
    if quirky {
        zw.create_header(quirky_header("ppt/", STORE)).unwrap();
    }
    for m in ms {
        if quirky {
            zw.create_header(quirky_header(&m.name, m.method)).unwrap();
            zw.write_all(&m.data).unwrap();
            continue;
        }
        let body = if m.method == DEFLATE {
            flate::deflate(&m.data, 9).unwrap()
        } else {
            m.data.clone()
        };
        zw.create_raw(FileHeader {
            name: m.name.clone().into(),
            method: m.method,
            crc32: crc32(&m.data),
            compressed_size64: body.len() as u64,
            uncompressed_size64: m.data.len() as u64,
            creator_version: 45,
            reader_version: 20,
            modified_date: 0x21,
            ..Default::default()
        })
        .unwrap();
        zw.write_all(&body).unwrap();
    }
    if !comment.is_empty() {
        zw.set_comment(comment).unwrap();
    }
    zw.close().unwrap();
    temp_file(name, &zw.into_inner())
}

/// BOM, CRLF line ends, single-quoted declaration, comments, a PI,
/// mc:AlternateContent, references, unusual whitespace inside tags and
/// pair-form empty elements.
const QUIRKY_SLIDE: &str = concat!(
    "\u{feff}<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\r\n",
    "<!-- quirky fixture -->\r\n",
    "<p:sld xmlns:a='http://schemas.openxmlformats.org/drawingml/2006/main'\r\n",
    "       xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"\r\n",
    "       xmlns:p='http://schemas.openxmlformats.org/presentationml/2006/main'\r\n",
    "       xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"\r\n",
    "       xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\"\r\n",
    "       mc:Ignorable=\"a14\" >\r\n",
    "  <p:cSld>\r\n",
    "    <p:spTree>\r\n",
    "      <p:nvGrpSpPr><p:cNvPr id='1' name=''/><p:cNvGrpSpPr></p:cNvGrpSpPr><p:nvPr /></p:nvGrpSpPr>\r\n",
    "      <p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>\r\n",
    "      <?pptxdriver note?>\r\n",
    "      <p:sp>\r\n",
    "        <p:nvSpPr><p:cNvPr id=\"2\"\tname = 'A &amp; B &#x2192; &#8594; &lt;C&gt;' descr=\"line&#10;two\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>\r\n",
    "        <p:spPr><a:xfrm rot=\"5400000\" flipH='1'><a:off x='914400'   y=\"1828800\"/><a:ext\r\n",
    "          cx=\"2286000\"\r\n",
    "          cy='1143000'\r\n",
    "        /></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst></a:avLst></a:prstGeom></p:spPr>\r\n",
    "        <p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"de-DE\"/><a:t xml:space=\"preserve\">  Grüße &amp; ünïcödé — 日本語 \u{1F600}  </a:t></a:r></a:p></p:txBody>\r\n",
    "      </p:sp>\r\n",
    "      <mc:AlternateContent>\r\n",
    "        <mc:Choice Requires=\"a14\">\r\n",
    "          <p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"Choice\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:prstGeom prst=\"ellipse\"><a:avLst/></a:prstGeom></p:spPr></p:sp>\r\n",
    "        </mc:Choice>\r\n",
    "        <mc:Fallback>\r\n",
    "          <p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"Fallback\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:sp>\r\n",
    "        </mc:Fallback>\r\n",
    "      </mc:AlternateContent>\r\n",
    "      <p:pic><p:nvPicPr><p:cNvPr id=\"5\" name=\"Logo\"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"rId2\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr/></p:pic>\r\n",
    "    </p:spTree>\r\n",
    "  </p:cSld>\r\n",
    "  <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>\r\n",
    "</p:sld >\r\n",
);

/// Default namespace redeclared on a child, prefix redeclared to another
/// URI, and an attribute far longer than any buffer.
const QUIRKY_LAYOUT: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>"#,
    "\n",
    r#"<sldLayout xmlns="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" type="blank">"#,
    r#"<cSld name=""#,
    "@LONG@",
    r#""><spTree><nvGrpSpPr><cNvPr id="1" name=""/><cNvGrpSpPr/><nvPr/></nvGrpSpPr>"#,
    r#"<grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></grpSpPr>"#,
    r#"<extLst xmlns:a="urn:not-drawingml"><a:ext uri="{00000000-0000-0000-0000-000000000000}"><x xmlns="urn:other-default"><y/></x></a:ext></extLst>"#,
    r#"</spTree></cSld><clrMapOvr><a:masterClrMapping/></clrMapOvr></sldLayout>"#,
);

/// A custom XML part with CDATA, a DOCTYPE-free prolog and trailing misc.
const CUSTOM_XML: &str = concat!(
    "<?xml version=\"1.0\"?>\n",
    "<data xmlns=\"urn:fixture\"><![CDATA[<raw> & ]] stuff]]><v n='1'>x</v></data>\n",
    "<!-- trailing -->\n",
);
