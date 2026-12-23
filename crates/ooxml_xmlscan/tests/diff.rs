//! Holds the lexer to the tree's scan.
use ooxml_tree::{Kind as NodeKind, Node, Visitor};
use ooxml_xmlscan::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// One node as a scan reports it.
#[derive(Debug, PartialEq)]
enum Event {
    /// An element's start, its name, and its attributes' names and values.
    Start(i64, String, Vec<(String, String)>),
    /// An element's whole span.
    End(i64, i64),
    Leaf(Kind, i64, i64),
}

#[derive(Default)]
struct Recorder(Vec<Event>);

impl Visitor for Recorder {
    fn start(&mut self, n: Node) -> gostd::Result<()> {
        let attrs = n
            .attrs_seq()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        self.0.push(Event::Start(
            n.span().unwrap().0,
            n.name().to_string(),
            attrs,
        ));
        Ok(())
    }
    fn end(&mut self, n: Node) -> gostd::Result<()> {
        let (s, e) = n.span().unwrap();
        self.0.push(Event::End(s, e));
        Ok(())
    }
    fn leaf(&mut self, n: Node) -> gostd::Result<()> {
        let kind = match n.kind() {
            NodeKind::TextNode => Kind::Text,
            NodeKind::CDataNode => Kind::CData,
            NodeKind::CommentNode => Kind::Comment,
            NodeKind::PINode => Kind::PI,
            NodeKind::DoctypeNode => Kind::Doctype,
            k => panic!("a leaf of kind {}", k.string()),
        };
        let (s, e) = n.span().unwrap();
        self.0.push(Event::Leaf(kind, s, e));
        Ok(())
    }
}

/// The lexer's view of src in the recorder's terms.
fn scan_events(src: &str) -> Vec<Event> {
    let (mut out, mut open, mut i) = (Vec::new(), Vec::new(), 0);
    while i < src.len() as i64 {
        let t = next(src, i).unwrap_or_else(|e| panic!("next at {i}: {e}"));
        assert!(
            t.start == i && t.end > i,
            "next at {i}: no progress ({t:?})"
        );
        match t.kind {
            Kind::StartTag | Kind::EmptyTag => {
                let mut all = Vec::new();
                for a in attrs(src, t) {
                    assert_eq!(find_attr(src, t, a.name(src)), Some(a));
                    all.push((a.name(src).to_string(), a.value(src).into_owned()));
                }
                out.push(Event::Start(t.start, t.name(src).to_string(), all));
                if t.kind == Kind::EmptyTag {
                    out.push(Event::End(t.start, t.end));
                } else {
                    open.push(t.start);
                }
            }
            Kind::EndTag => out.push(Event::End(
                open.pop().expect("an end tag closes nothing"),
                t.end,
            )),
            kind => out.push(Event::Leaf(kind, t.start, t.end)),
        }
        i = t.end;
    }
    assert_eq!(i, src.len() as i64);
    out
}

/// Compares the lexer with the tree's scan over src, which the tree must
/// accept, and element_end with every element's span.
fn differential(src: &'static str, what: &str) {
    let mut want = Recorder::default();
    ooxml_tree::scan_string(src, &mut want).unwrap();
    let got = scan_events(src);
    assert_eq!(got.len(), want.0.len(), "{what}");
    for (g, w) in got.iter().zip(&want.0) {
        assert_eq!(g, w, "{what}");
    }
    // Small parts only: this walks each element's content.
    if src.len() > 1 << 20 {
        return;
    }
    let ends: BTreeMap<i64, i64> = got
        .iter()
        .filter_map(|e| {
            if let Event::End(s, e) = e {
                Some((*s, *e))
            } else {
                None
            }
        })
        .collect();
    for (start, end) in ends {
        assert_eq!(
            element_end(src, next(src, start).unwrap()).unwrap().1,
            end,
            "{what}"
        );
    }
}

#[test]
fn differential_fixtures() {
    for src in [
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<!DOCTYPE a [<!ENTITY x \"y\">]><a xmlns=\"u\" xmlns:p='v'>\
         <p:b c=\"&lt;&#x41;\" d='\"'/>t&amp;u<![CDATA[<x>]]><!--c--><?pi d?><e\n>\n</e></a>\n<!--tail-->",
        "<worksheet><sheetData><row r=\"1\" spans=\"1:2\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"B1\">\
         <f>SUM(A1:A2)&gt;0</f><v>1</v></c></row></sheetData></worksheet>",
        "<!DOCTYPE r [<!-- ] > -->]><r x='&amp;'/>",
        "<a\n b = '>' ><![CDATA[</a>]]></a >",
        "<x:a xmlns:x=\"u\" x:b=\"&amp;\"><x:c/></x:a >",
    ] {
        differential(src, src);
    }
    let mut files = Vec::new();
    packages(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata"),
        &mut files,
    );
    assert!(!files.is_empty(), "no fixture packages found");
    for p in files {
        assert!(
            check_package(&p) > 0,
            "{}: no XML part checked",
            p.display()
        );
    }
}

/// Collects the OOXML packages under dir.
fn packages(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            packages(&p, out);
        } else if p.extension().is_some_and(|x| {
            ["xlsx", "xlsm", "pptx", "pptm", "docx", "docm"]
                .iter()
                .any(|e| x.eq_ignore_ascii_case(e))
        }) {
            out.push(p);
        }
    }
}

/// Runs the differential on each XML part of a zip that the tree accepts,
/// and returns how many it compared.
fn check_package(p: &Path) -> usize {
    let r = gostd::zip::Reader::new(Rc::new(std::fs::read(p).unwrap())).unwrap();
    let mut n = 0;
    for f in &r.file {
        let name = f.name_str().to_lowercase();
        if !name.ends_with(".xml") && !name.ends_with(".rels") {
            continue;
        }
        let Ok(data) = f.read_all() else { continue };
        if ooxml_tree::check(&data).is_ok()
            && let Ok(src) = String::from_utf8(data)
        {
            differential(
                Box::leak(src.into_boxed_str()),
                &format!("{} {name}", p.display()),
            );
            n += 1;
        }
    }
    n
}

/// On bytes the tree accepts the lexer reports exactly the tree's nodes;
/// on any text nothing panics and every token makes progress.
#[test]
fn next_on_any_text() {
    let pieces = [
        "<a>",
        "</a>",
        "<a/>",
        "<a b=\"1\"",
        " c='&amp;'",
        ">",
        "/>",
        "<!--",
        "-->",
        "<![CDATA[",
        "]]>",
        "<!DOCTYPE r [",
        "]>",
        "<?x",
        "?>",
        "&#65;",
        "é",
        "\r\n",
        "'",
        "\"",
        "=",
        " ",
        "<",
        "xmlns:x=\"u\"",
        "]]",
        "<x:r x:s=\"1\">",
    ];
    let mut seed = 1u64;
    let mut rnd = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let mut accepted = 0;
    for _ in 0..20000 {
        let s: String = (0..=rnd(8)).map(|_| pieces[rnd(pieces.len())]).collect();
        if ooxml_tree::check(s.as_bytes()).is_ok() {
            differential(Box::leak(s.clone().into_boxed_str()), &s);
            accepted += 1;
        }
        let mut i = 0;
        while i < s.len() as i64 {
            let Ok(t) = next(&s, i) else {
                i += 1;
                continue;
            };
            assert!(
                t.start == i && t.end > i && t.end <= s.len() as i64,
                "{s:?} at {i}: {t:?}"
            );
            t.local(&s);
            for a in attrs(&s, t) {
                a.value(&s);
                assert!(find_attr(&s, t, a.name(&s)).is_some());
            }
            element_end(&s, t).ok();
            let edits = [
                AttrEdit {
                    name: "r".to_string(),
                    value: "A1".to_string(),
                    remove: false,
                },
                AttrEdit {
                    name: "b".to_string(),
                    value: String::new(),
                    remove: true,
                },
            ];
            assert_eq!(edit_tag(&s, t, &edits).is_ok(), t.is_element());
            i = t.end;
        }
    }
    assert!(accepted > 100, "only {accepted} texts were XML");
}
