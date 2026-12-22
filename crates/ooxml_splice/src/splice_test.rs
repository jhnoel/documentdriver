use crate::*;
use ooxml_tree::Node;

const SHEET: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:x14ac=\"urn:x14ac\">\
<dimension ref=\"A1:B2\"/><sheetData><row r=\"1\"><c r=\"A1\"><v>1</v></c><c r=\"B1\" t=\"s\"><v>0</v></c></row>\
<row r=\"2\" x14ac:dyDescent=\"0.25\"><c r=\"A2\"><f>A1+1</f><v>2</v></c></row></sheetData><!-- c --></worksheet>";
const CELL: &str = "<c r=\"A1\"><v>1</v></c>";
const ROW2: &str =
    "<row r=\"2\" x14ac:dyDescent=\"0.25\"><c r=\"A2\"><f>A1+1</f><v>2</v></c></row>";

/// Where s first occurs in the sheet.
fn at(s: &str) -> i64 {
    SHEET.find(s).unwrap() as i64
}

/// The span of the first occurrence of s in the sheet.
fn span(s: &str) -> (i64, i64) {
    (at(s), at(s) + s.len() as i64)
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn well_formed(s: &str) -> bool {
    ooxml_tree::check(s.as_bytes()).is_ok()
}

#[test]
fn replace() {
    let p = new(SHEET);
    assert!(p.empty() && p.len() == SHEET.len() as i64 && p.string() == SHEET);
    let (s, e) = span(CELL);
    p.replace(s, e, CELL).unwrap();
    assert!(p.empty(), "an identity replacement is kept");
    p.replace(s, e, "<c r=\"A1\"><v>42</v></c>").unwrap();
    let (s2, e2) = span(ROW2);
    p.replace(s2, e2, "").unwrap();
    // Given out of order: an insertion before the first edit.
    let ins = at("<row r=\"1\">");
    p.replace(ins, ins, "<row r=\"0\"/>").unwrap();
    let want = SHEET
        .replace(CELL, "<c r=\"A1\"><v>42</v></c>")
        .replace(ROW2, "")
        .replace("<row r=\"1\">", "<row r=\"0\"/><row r=\"1\">");
    assert_eq!((p.string(), p.len()), (want.clone(), want.len() as i64));
    let mut b = Vec::new();
    assert_eq!(p.write_to(&mut b).unwrap(), want.len() as i64);
    assert_eq!(b, want.as_bytes());
    assert_eq!(
        p.spans(),
        [(ins, ins), (s, e), (s2, e2)].map(|(start, end)| Span { start, end })
    );
    p.check().unwrap();
    assert!(well_formed(&p.string()));
}

#[test]
fn replace_overlap() {
    let p = new(SHEET);
    let (s, e) = span(CELL);
    p.replace(s, e, "<c r=\"A1\"/>").unwrap();
    for (name, start, end, ok) in [
        ("same span", s, e, false),
        ("inside", s + 1, e - 1, false),
        ("straddles start", s - 1, s + 1, false),
        ("straddles end", e - 1, e + 1, false),
        ("covers", s - 1, e + 1, false),
        ("insertion inside", s + 3, s + 3, false),
        ("insertion at start", s, s, true),
        ("second insertion at start", s, s, true),
        ("insertion at end", e, e, true),
        ("adjacent after", e, e + 1, true),
        ("adjacent before", s - 1, s, true),
    ] {
        match p.replace(start, end, "<x/>") {
            Ok(()) => assert!(ok, "{name}"),
            Err(err) => assert!(!ok && err.is(&err_overlap()), "{name}: {err}"),
        }
    }
    assert!(p.replace(-1, 0, "").is_err());
    let n = SHEET.len();
    let err = p.replace(0, n as i64 + 1, "").unwrap_err();
    assert_eq!(
        err.to_string(),
        format!(
            "splice: span [0, {}) outside the original ({n} bytes)",
            n + 1
        )
    );
    // Insertions at one point keep call order and precede a span starting
    // there.
    let q = new("<a><b/></a>");
    for (start, end, repl) in [
        (3, 3, "<x/>"),
        (3, 3, "<y/>"),
        (3, 7, "<c/>"),
        (3, 3, "<z/>"),
    ] {
        q.replace(start, end, repl).unwrap();
    }
    assert_eq!(q.string(), "<a><x/><y/><z/><c/></a>");
}

#[test]
fn check_spans() {
    let (cell, cell_end) = span(CELL);
    let v1 = at("<v>1</v>");
    let sd = span("<sheetData>").1;
    let sd_end = at("</sheetData>");
    let (comment, comment_end) = span("<!-- c -->");
    let formula = at("A1+1");
    let (span_fault, repl_fault) = (Some(err_span()), Some(err_replacement()));
    for (name, start, end, repl, want) in [
        ("one element", cell, cell_end, "<c r=\"A1\"/>", &None),
        ("run of siblings", cell, at("</row>"), "", &None),
        ("text node", v1 + 3, v1 + 4, "7", &None),
        (
            "insertion at content start",
            sd,
            sd,
            "<row r=\"0\"/>",
            &None,
        ),
        (
            "insertion at content end",
            sd_end,
            sd_end,
            "<row r=\"9\"/>",
            &None,
        ),
        (
            "insertion between children",
            cell_end,
            cell_end,
            "<c r=\"Z1\"/>",
            &None,
        ),
        ("comment node", comment, comment_end, "", &None),
        (
            "root's content",
            at("<dimension"),
            at("</worksheet>"),
            "<sheetData/>",
            &None,
        ),
        ("prefixed in scope", cell, cell, "<x14ac:e/>", &None),
        (
            "declared inside",
            cell,
            cell,
            "<p:e xmlns:p=\"urn:p\"/>",
            &None,
        ),
        ("inside a start tag", cell + 2, cell + 4, "", &span_fault),
        ("insertion at text start", v1 + 3, v1 + 3, "<x/>", &None),
        ("inside text", formula + 2, formula + 2, "<x/>", &span_fault),
        ("part of text", formula, formula + 2, "", &span_fault),
        (
            "inside a comment",
            comment + 5,
            comment + 5,
            "<x/>",
            &span_fault,
        ),
        ("crosses parents", cell, sd_end, "", &span_fault),
        ("start tag only", cell, cell + 10, "", &span_fault),
        (
            "the root",
            at("<worksheet"),
            SHEET.len() as i64,
            "<w/>",
            &span_fault,
        ),
        ("the prolog", 0, 0, "<!-- -->", &span_fault),
        ("undeclared prefix", cell, cell, "<q:e/>", &repl_fault),
        ("unbalanced", cell, cell, "<c>", &repl_fault),
        ("stray end tag", cell, cell, "</c>", &repl_fault),
        ("bad entity", cell, cell, "&nbsp;", &repl_fault),
        (
            "xml declaration",
            cell,
            cell,
            "<?xml version=\"1.0\"?>",
            &repl_fault,
        ),
    ] {
        let p = new(SHEET);
        p.replace(start, end, repl).unwrap();
        match (p.check(), want) {
            (Ok(()), None) => assert!(
                well_formed(&p.string()),
                "{name}: the result is not well formed"
            ),
            (Err(err), Some(want)) => assert!(err.is(want), "{name}: {err}"),
            (got, _) => panic!("{name}: {got:?}, want {want:?}"),
        }
    }
}

#[test]
fn check_malformed_original() {
    let p = new("<a><b></a>");
    p.replace(3, 3, "<c/>").unwrap();
    assert!(
        p.check()
            .unwrap_err()
            .to_string()
            .starts_with("splice: original: ")
    );
}

/// "]]>" made where text of the original meets a replacement's, which
/// neither piece has alone.
#[test]
fn check_junction() {
    for (orig, edits) in [
        ("<a>]]<b/>></a>", &[(5, 9, "")][..]), // a deletion joins "]]" and ">"
        ("<a>]]<b/></a>", &[(5, 9, ">")]),     // raw text after "]]"
        ("<a><b/>></a>", &[(3, 7, "]]")]),     // text before ">"
        ("<a>]<b/>></a>", &[(4, 8, "]")]),     // three pieces
        ("<a>]<b/><c/>></a>", &[(4, 8, "]"), (8, 12, "")]), // with an empty piece beside
    ] {
        let p = new(orig);
        for &(start, end, repl) in edits {
            p.replace(start, end, repl).unwrap();
        }
        assert!(!well_formed(&p.string()), "{orig}: the case is well formed");
        assert!(p.check().unwrap_err().is(&err_replacement()), "{orig}");
    }
    // "]]>" inside a piece's CDATA is markup, not a junction fault.
    let p = new("<a><![CDATA[x]]><b/></a>");
    p.replace(16, 20, "<c/>").unwrap();
    p.check().unwrap();
}

#[test]
fn check_remembered() {
    let p = new(SHEET);
    let (s, e) = span("<v>1</v>");
    p.replace(s, e, "<v>2</v>").unwrap();
    p.check().unwrap();
    assert!(p.checked.get());
    let (s, e) = span("<!-- c -->");
    p.replace(s, e, "<bad").unwrap();
    assert!(!p.checked.get(), "a check is remembered across a change");
    assert!(p.check().unwrap_err().is(&err_replacement()));
}

/// Over a proved original, check stops after the last span, so a fault
/// past it is not seen (the caller's proof covers it); new's check scans
/// the whole original and sees it.
#[test]
fn check_well_formed_stops() {
    let orig = "<a><b/><c></a>"; // malformed after <b/>
    for (p, ok) in [(new(orig), false), (new_well_formed(orig), true)] {
        p.replace(3, 7, "<d/>").unwrap();
        assert_eq!(p.check().is_ok(), ok);
    }
    // Span faults before the stop are found as by new.
    let p = new_well_formed(SHEET);
    p.replace(at(CELL) + 2, at(CELL) + 4, "").unwrap();
    assert!(p.check().unwrap_err().is(&err_span()));
}

#[test]
fn writer() {
    let mut w = Writer::default();
    w.start("c");
    w.attr("r", "A\"1<&>\t\n\r");
    w.start("is");
    w.start("t");
    w.attr("xml:space", "preserve");
    w.text(" a<b>&c\r ");
    w.end();
    w.end();
    w.start("v");
    w.end();
    w.end();
    let got = w.string().unwrap();
    assert_eq!(
        got,
        "<c r=\"A&quot;1&lt;&amp;&gt;&#9;&#10;&#13;\"><is><t xml:space=\"preserve\"> a&lt;b&gt;&amp;c&#13; </t></is><v/></c>"
    );
    assert!(well_formed(&format!("<r>{got}</r>")));
    type Case = (&'static str, fn(&mut Writer));
    let cases: [Case; 7] = [
        ("splice: invalid element name \"1c\"", |w| w.start("1c")),
        ("splice: invalid element name \"a:b:c\"", |w| {
            w.start("a:b:c")
        }),
        ("splice: invalid attribute name \"r r\"", |w| {
            w.start("c");
            w.attr("r r", "")
        }),
        ("splice: attribute r outside a start tag", |w| {
            w.start("c");
            w.text("x");
            w.attr("r", "")
        }),
        ("splice: text is not XML characters", |w| {
            w.start("c");
            w.text("\x01")
        }),
        ("splice: element c not closed", |w| w.start("c")),
        ("splice: End with no open element", |w| w.end()),
    ];
    for (want, f) in cases {
        let mut w = Writer::default();
        f(&mut w);
        assert_eq!(w.string().unwrap_err().to_string(), want);
    }
    w.reset();
    w.text("x");
    assert_eq!(w.string().unwrap(), "x");
}

/// For each element with content, the positions between the nodes of its
/// content, from the parsed tree: independent of check's scan.
fn boundaries(n: Node, doc: ooxml_tree::Document, out: &mut Vec<Vec<i64>>) {
    if n.kind() != ooxml_tree::Kind::ElementNode || n.end_tag().is_empty() {
        return;
    }
    let mut b = vec![n.span_in(doc).unwrap().0 + n.start_tag().len() as i64];
    b.extend(n.children_seq().map(|c| c.span_in(doc).unwrap().1));
    out.push(b);
    n.children_seq().for_each(|c| boundaries(c, doc, out));
}

/// Applies replacements chosen at random to well-formed originals: some
/// over spans of whole sibling nodes with writer-built content, some over
/// arbitrary offsets or with raw content. Check never passes a patch whose
/// result is not well formed, and passes one made only of node spans and
/// writer content with names in scope whose result is well formed (a
/// deletion can join "]]" and ">").
#[test]
fn random_patches() {
    let origs = [
        SHEET,
        "<a xmlns:q=\"u\"><b>t</b><!--c--><?p x?><![CDATA[d]]></a>",
        "<a><b/></a>",
        "<a>]]<b/>></a>",
        "<a>]]<A/>></a>",
        "<a>x]<b/>]<c>é</c>></a>",
    ];
    let raws = ["<x/>", "a&amp;b", "]]>", "<b>", "", ">", "]"];
    let mut seed = 7u64;
    let mut rnd = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let mut passed = 0;
    for _ in 0..20000 {
        let src = leak(origs[rnd(origs.len())]);
        let raw = raws[rnd(raws.len())];
        let doc = ooxml_tree::parse_string(src).unwrap();
        let mut bounds = Vec::new();
        boundaries(doc.root().unwrap(), doc, &mut bounds);
        let (p, q) = (new(src), new_well_formed(src));
        let mut clean = true; // only node spans and in-scope writer content so far
        for _ in 0..=rnd(3) {
            let (a, b);
            if rnd(4) > 0 {
                let bs = &bounds[rnd(bounds.len())];
                (a, b) = (bs[rnd(bs.len())], bs[rnd(bs.len())]);
            } else {
                (a, b) = (rnd(src.len() + 1) as i64, rnd(src.len() + 1) as i64);
                clean = false;
            }
            let mut repl = raw.to_string();
            if rnd(4) > 0 {
                let name = ["a", "row", "c", "x14ac:e", "q:e"][rnd(5)];
                let mut w = Writer::default();
                w.start(name);
                w.attr("r", raw);
                w.text(raw);
                w.end();
                repl = w.string().unwrap();
                clean &= !name.contains(':') || name == "x14ac:e" && src == SHEET;
            } else {
                clean = false;
            }
            let got = p.replace(a.min(b), a.max(b), repl.clone());
            assert_eq!(got.is_ok(), q.replace(a.min(b), a.max(b), repl).is_ok());
        }
        let ok = p.check();
        // Over a proved original the early stop changes the cost only.
        assert_eq!(ok.is_ok(), q.check().is_ok());
        let mut out = Vec::new();
        p.write_to(&mut out).unwrap();
        let fine = ooxml_tree::check(&out).is_ok();
        assert!(
            ok.is_err() || fine,
            "check passed but the result is not well formed: {}",
            p.string()
        );
        assert!(
            ok.is_ok() || !clean || !fine,
            "node spans with writer content refused: {ok:?}\n{}",
            p.string()
        );
        assert_eq!(p.len(), out.len() as i64);
        passed += ok.is_ok() as usize;
    }
    assert!(passed > 1000, "only {passed} patches passed");
}
