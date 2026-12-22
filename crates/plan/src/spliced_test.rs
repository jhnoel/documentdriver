use crate::plan_test::{Fixture, SLIDE1, begin_deck};
use crate::*;
use ooxml_splice::{Patch, Span};
use std::rc::Rc;

/// Patches slide1 by replacing its first <a:off .../> element and returns
/// the patch and that element's span.
fn spliced_slide(f: &Fixture) -> (Rc<Patch>, Span) {
    let pt = f.w.pkg.part(SLIDE1).unwrap();
    let orig = pt.original_string().unwrap().unwrap();
    let s = orig.find("<a:off ").unwrap();
    let e = s + orig[s..].find("/>").unwrap() + 2;
    let sp = Span {
        start: s as i64,
        end: e as i64,
    };
    let p = ooxml_splice::new(orig);
    p.replace(sp.start, sp.end, r#"<a:off x="1" y="2"/>"#)
        .unwrap();
    pt.set_patch(&p).unwrap();
    (p, sp)
}

fn span(start: i64, end: i64) -> Span {
    Span { start, end }
}

/// A spliced part is verified by its spans, with no tree: changes inside
/// the declared spans commit, and the saved part is the patch's result.
#[test]
fn test_declare_spliced_commits() {
    type Spans = fn(Span) -> Vec<Span>;
    let cases: [(&str, Spans); 4] = [
        ("exact", |sp| vec![sp]),
        ("wider", |sp| vec![span(sp.start - 5, sp.end + 5)]),
        ("touching halves", |sp| {
            let mid = (sp.start + sp.end) / 2;
            vec![span(mid, sp.end), span(sp.start, mid)]
        }),
        ("overlapping, one long", |sp| {
            vec![span(sp.start - 1, sp.end + 1), span(sp.start, sp.start + 1)]
        }),
    ];
    for (name, declare) in cases {
        let f = begin_deck();
        let mut want = String::new();
        let op = &mut || {
            let (p, sp) = spliced_slide(&f);
            want = p.string();
            f.w.ws.declare_spliced(SLIDE1, &declare(sp));
            Ok(())
        };
        f.tx.run("splice", op).unwrap();
        f.w.verify().unwrap_or_else(|e| panic!("{name}: {e}"));
        f.tx.commit().unwrap_or_else(|e| panic!("{name}: {e}"));
        let pkg = opc::open(&f.path).unwrap();
        assert!(
            pkg.part(SLIDE1).unwrap().bytes().unwrap()[..] == *want.as_bytes(),
            "{name}: not the patch's result"
        );
    }
}

/// An insertion point at either end of a declared span is inside it.
#[test]
fn test_declare_spliced_insertion_at_ends() {
    let f = begin_deck();
    let (p, sp) = spliced_slide(&f);
    p.replace(sp.end, sp.end, r#"<a:ext cx="1" cy="1"/>"#)
        .unwrap();
    f.w.ws.declare_spliced(SLIDE1, &[sp]);
    f.w.verify().unwrap();
    f.tx.rollback();
}

/// A change outside the declared spans is refused, and so is a spliced part
/// changed other than by its patch; nothing is written.
#[test]
fn test_declare_spliced_refuses() {
    type Declare = fn(Span) -> Vec<Span>;
    let cases: [(&str, Option<Declare>); 5] = [
        ("outside", Some(|sp| vec![span(0, sp.start)])),
        (
            "straddles the end",
            Some(|sp| vec![span(sp.start, sp.end - 1)]),
        ),
        (
            "gap between spans",
            Some(|sp| vec![span(sp.start, sp.start + 2), span(sp.start + 3, sp.end)]),
        ),
        ("no spans", Some(|_| Vec::new())),
        ("changed by tree", None),
    ];
    for (name, declare) in cases {
        let f = begin_deck();
        let op = &mut || {
            if let Some(declare) = declare {
                let (_, sp) = spliced_slide(&f);
                f.w.ws.declare_spliced(SLIDE1, &declare(sp));
            } else {
                f.shapes()[0].set_attr("spliced", "no").unwrap();
                f.w.ws.declare_spliced(SLIDE1, &[span(0, 1 << 30)]);
            }
            Ok(())
        };
        f.tx.run(name, op).unwrap();
        for r in [f.w.verify(), f.tx.commit()] {
            assert!(r.unwrap_err().is(&err_undeclared()), "{name}");
        }
        f.assert_untouched();
    }
}
