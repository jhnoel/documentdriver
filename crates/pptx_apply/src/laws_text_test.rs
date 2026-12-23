//! The text laws through the read model:
//!
//!   - agreement: the read model's HTML parses in the text grammar (its
//!     equations under the object's address), is a fixed point of parsing
//!     and rendering, and shows the same body as the text reader does of the
//!     same p:txBody;
//!   - set round trip: html(read(set(h))) is h, for h an edit of every text
//!     body (text appended, bold toggled, a scheme colour, alignment, a new
//!     paragraph), all bodies of a deck written at once, by splicing the
//!     built paragraphs into the slide parts, and the deck read again.
//!
//! laws_text_ops_test runs the same edit through the operations.
use crate::deck_test::{all, deck as slide_deck, shape, slide};
use crate::laws_test::*;
use crate::*;
use gostd::Result;
use ooxml_tree::Node;
use pptx_derive::{Color as Paint, DML, PML, child, is};
use pptx_model::Slide;
use pptx_ops_text::{self as text, Body, Color, Fill, Fmt, PFmt, Para, Run};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// solid is the solid fill of one colour.
fn solid(kind: &str, val: &str, hex: &str) -> Fill {
    let color = Paint {
        kind: kind.into(),
        val: val.into(),
        ..Default::default()
    };
    Fill {
        kind: "solid".into(),
        color: Color {
            color,
            hex: hex.into(),
        },
    }
}

/// agent_edit changes a body the way an agent might.
pub(crate) fn agent_edit(b: &Body) -> Body {
    let mut out = Body::default();
    for (i, p) in b.paras.iter().enumerate() {
        let mut q = p.clone();
        let runs: Vec<usize> = (0..q.runs.len()).filter(|&k| !q.runs[k].br).collect();
        if let (Some(&first), Some(&last)) = (runs.first(), runs.last()) {
            if q.runs[last].fld == 0 {
                q.runs[last].text += " x";
            } else {
                // A field's text is derived.
                q.runs.push(Run {
                    text: " x".into(),
                    ..Run::default()
                });
            }
            let f = &mut q.runs[first].fmt;
            f.b = if f.b == "on" { "" } else { "on" }.into();
            // Letter spacing on the first run, a strike on the last.
            f.spc = "1.5pt".into();
            if let Some(&second) = runs.get(1) {
                q.runs[second].fmt.fill = solid("scheme", "accent3", "");
            }
            let l = &mut q.runs[last].fmt;
            l.strike = if l.strike == "sngStrike" {
                ""
            } else {
                "sngStrike"
            }
            .into();
        } else {
            q.runs.push(Run {
                text: "x".into(),
                ..Default::default()
            });
        }
        if i == 0 {
            q.algn = "r".into();
            (q.pf.ln_spc, q.pf.spc_bef) = ("120%".into(), "6pt".into());
        }
        out.paras.push(q);
        if i == 0 {
            let fmt = Fmt {
                size: "20".into(),
                lang: "en-GB".into(),
                cap: "small".into(),
                baseline: "30%".into(),
                highlight: solid("srgb", "FFFF00", "FFFF00"),
                ..Default::default()
            };
            out.paras.push(Para {
                lvl: p.lvl,
                bullet: if p.bullet == "picture" {
                    String::new()
                } else {
                    p.bullet.clone()
                },
                pf: PFmt {
                    mar_l: "18pt".into(),
                    indent: "-9pt".into(),
                    ..Default::default()
                },
                runs: vec![Run {
                    text: "new".into(),
                    fmt,
                    ..Default::default()
                }],
                ..Default::default()
            });
        }
    }
    out
}

/// parsed is the body of the HTML read shows for the object at an address.
/// Every equation placeholder in it must be under that address.
pub(crate) fn parsed(html: &str, at: &str) -> Body {
    let b = text::parse_at(html, at)
        .unwrap_or_else(|e| panic!("{at}: the shown html does not parse: {e}\n{html}"));
    let foreign = b
        .paras
        .iter()
        .flat_map(|p| &p.runs)
        .find(|r| !r.ref_.is_empty());
    assert!(
        foreign.is_none(),
        "{at}: data-ref {:?} is not an equation of the object\n{html}",
        foreign.map(|r| &r.ref_)
    );
    b
}

/// LawRels reads a slide's hyperlink relationships for the builder and the
/// text reader. The edits here add no links.
struct LawRels(Rc<opc::Rels>);

impl text::Ctx for LawRels {
    /// color shows no colour, as the text operations do.
    fn color(&self, _: &str, _: Option<Node>) -> Option<String> {
        Some(String::new())
    }
    /// link is the target of a relationship.
    fn link(&self, rid: &str) -> Option<(String, bool)> {
        let rel = self.0.get(rid)?;
        let external = rel.external();
        Some((rel.target, external))
    }
}

impl text::Rels for LawRels {
    /// hyperlink refuses a new link.
    fn hyperlink(&self, _: &str) -> Result<String> {
        Err(gostd::errorf!("no new links in this law"))
    }
    /// prune keeps every relationship.
    fn prune(&self, _: &[String]) -> Result<()> {
        Ok(())
    }
}

/// shown_bodies are the objects with text that the read model shows on a
/// slide: address, HTML and p:txBody in the slide part src, parsed
/// separately.
fn shown_bodies(s: &Slide, src: &[u8]) -> Vec<(String, String, Node)> {
    let mut by_bytes: HashMap<Vec<u8>, Vec<Node>> = HashMap::new();
    ooxml_tree::parse(src)
        .unwrap()
        .root()
        .unwrap()
        .walk(&mut |n| {
            if child(n, PML, "txBody").is_some() {
                by_bytes.entry(n.bytes()).or_default().push(n);
            }
            true
        });
    let mut out = Vec::new();
    for o in s.objects.borrow().iter() {
        let Some(t) = o.text.borrow().clone() else {
            continue;
        };
        let at = format!("{}/{}", s.name, o.id);
        let same = by_bytes
            .get_mut(&o.element_xml())
            .filter(|same| !same.is_empty());
        let e = same
            .unwrap_or_else(|| panic!("{at}: element not found in the part"))
            .remove(0);
        out.push((at, t.html.clone(), child(e, PML, "txBody").unwrap()));
    }
    out
}

/// paragraph_span is the byte range of a body that writing its paragraphs
/// replaces: from the first to the last, or the place where they go.
fn paragraph_span(body: Node) -> (usize, usize) {
    let spans: Vec<_> = body
        .elements()
        .into_iter()
        .filter(|&c| is(c, DML, "p"))
        .map(|p| p.span().unwrap())
        .collect();
    let (start, end) = match (spans.first(), spans.last()) {
        (Some(first), Some(last)) => (first.0, last.1),
        _ => {
            let before = child(body, DML, "lstStyle").or_else(|| child(body, DML, "bodyPr"));
            let end = before.unwrap().span().unwrap().1;
            (end, end)
        }
    };
    (start as usize, end as usize)
}

/// edit_slide checks the agreement law on every text body of a slide whose
/// part is src, and returns the part with every body edited, with the HTML
/// each object must then show, by address.
fn edit_slide(
    s: &Slide,
    src: &[u8],
    rels: Rc<opc::Rels>,
    c: &mut Counts,
) -> (Vec<u8>, BTreeMap<String, String>) {
    let rels = Rc::new(LawRels(rels));
    let (mut spans, mut want) = (Vec::new(), BTreeMap::new());
    for (at, html, body) in shown_bodies(s, src) {
        let b = parsed(&html, &at);
        assert_eq!(
            text::render_at(&b, &at),
            html,
            "{at}: the model's html is not a fixed point"
        );
        let read = text::read_body_with(body, Some(&*rels));
        assert!(
            text::equal(&b, &read),
            "{at}: the model shows {html}, the text reader {}",
            text::render(&read)
        );
        c.add("text agree", 1);
        let edited = agent_edit(&b);
        match text::build_with(body, &edited, Some(rels.clone())) {
            Ok((fragment, _)) => {
                spans.push((paragraph_span(body), fragment));
                want.insert(at.clone(), text::render_at(&edited, &at));
            }
            Err(_) => {
                c.add("text edit refused", 1);
                want.insert(at, html);
            }
        }
    }
    spans.sort_by_key(|(span, _)| *span);
    let (mut out, mut done) = (Vec::new(), 0);
    for ((start, end), fragment) in spans {
        assert!(done <= start, "{}: overlapping text bodies", s.name);
        out.extend_from_slice(&src[done..start]);
        out.extend(fragment);
        done = end;
    }
    out.extend_from_slice(&src[done..]);
    (out, want)
}

/// deck runs the text laws on the deck at path. They write one file however
/// many bodies the deck has, so they need no budget.
pub(crate) fn deck(path: &str, _: usize) -> Counts {
    let mut c = Counts::default();
    let Ok((p, d)) = pptx_model::open(path) else {
        c.add("text unreadable", 1);
        return c;
    };
    let p = Opened(p);
    let mut edited = Vec::new();
    for part in &d.slides {
        let Ok(s) = read_complete(&d, part) else {
            c.add("text slide unreadable", 1);
            continue;
        };
        let slide = p.0.part(part).unwrap();
        let src = slide.bytes().unwrap();
        let (out, want) = edit_slide(&s, &src, p.0.rels(part).unwrap(), &mut c);
        if out != src {
            edited.push((slide, out, part.to_string(), want));
        }
    }
    if edited.is_empty() {
        return c;
    }
    let dir = laws::TempDir::new();
    let dst = dir.file("edited.pptx");
    edited
        .iter()
        .for_each(|(slide, out, _, _)| slide.set_bytes(out));
    p.0.save_as(&dst).unwrap();
    let (q, d) =
        pptx_model::open(&dst).unwrap_or_else(|e| panic!("{path}: edited deck unreadable: {e}"));
    let _q = Opened(q);
    for (_, _, part, want) in &edited {
        let s = d
            .read_slide(part)
            .unwrap_or_else(|e| panic!("{path} {part}: edited slide unreadable: {e}"));
        let objects = s.objects.borrow();
        let shown = objects.iter().filter_map(|o| {
            Some((
                format!("{}/{}", s.name, o.id),
                o.text.borrow().as_ref()?.html.clone(),
            ))
        });
        let shown: BTreeMap<_, _> = shown.collect();
        for (at, html) in want {
            assert_eq!(shown.get(at), Some(html), "{path} {at}: read back");
        }
        c.add("text read back", want.len());
    }
    c
}

/// EQUATIONS is a shape s3 holding an inline equation between runs and a
/// display equation in a paragraph of its own, outside mc:AlternateContent
/// with a14 declared on the shape, as LibreOffice's import-characters.pptx
/// has it (the equations reduced from pandoc's equations.pptx).
const EQUATIONS: &str = concat!(
    r#"<p:sp xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main"><p:nvSpPr><p:cNvPr id="3" name="TextBox 3"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>"#,
    r#"<p:spPr><a:xfrm><a:off x="457200" y="1371600"/><a:ext cx="2583656" cy="619337"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>"#,
    r#"<p:txBody><a:bodyPr/><a:lstStyle/>"#,
    r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>The mean is </a:t></a:r>"#,
    r#"<a14:m><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath></a14:m>"#,
    r#"<a:r><a:rPr lang="en-US"/><a:t> here.</a:t></a:r></a:p>"#,
    r#"<a:p><a:pPr algn="ctr"/><a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>E</m:t></m:r><m:r><m:t>=</m:t></m:r><m:r><m:t>m</m:t></m:r></m:oMath></m:oMathPara></a14:m><a:endParaRPr lang="en-US"/></a:p>"#,
    r#"</p:txBody></p:sp>"#,
);

/// equation_deck is a deck of one slide with a title s2 and the shape
/// EQUATIONS.
pub(crate) fn equation_deck() -> String {
    slide_deck(&slide(&[shape(2, "Title"), EQUATIONS.into()]))
}

/// The text laws on every committed fixture deck.
#[test]
fn text_laws() {
    let mut c = Counts::default();
    for (_, path) in all() {
        c.merge(deck(&path, 1000));
    }
    c.want(&["text agree", "text read back"]);
}

/// The text laws where text holds equations, which read shows as
/// placeholders under the shape's address: both bodies agree, and an edit
/// that keeps the equations reads back as written.
#[test]
fn text_laws_equations() {
    let want = [("text agree", 2), ("text read back", 2)].map(|(name, n)| (name.to_string(), n));
    assert_eq!(deck(&equation_deck(), 1000).0, want.into());
}
