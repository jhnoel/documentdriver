//! The laws of cell hyperlinks.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use laws::{Suite, Target, TempDir};
use ooxml_ctypes::REL_HYPERLINK;
use std::rc::Rc;
use xlsx_ops::{RangeDeleteHyperlink, RangeSetHyperlink, at_range};
use xlsx_read::HyperlinkEntry;

/// hl_book is the hyperlink workbook. Budget holds a URL link on A1
/// (rIdL1), an internal link on B2:B3 with a tooltip, a mailto link on A5
/// (rIdL2), and two links on C7 and D7 sharing rIdL3; Other is a second
/// sheet; Rate a defined name.
pub(crate) fn hl_book() -> Book {
    let link = |id: &str, target: &str| {
        format!(
            r#"<Relationship Id="{id}" Type="{REL_HYPERLINK}" Target="{target}" TargetMode="External"/>"#
        )
    };
    Book {
        defined_names: r#"<definedName name="Rate">0.2</definedName>"#.into(),
        sheets: vec![
            Sheet {
                name: "Budget".into(),
                dimension: "A1:D7".into(),
                rows: concat!(
                    r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Docs</t></is></c></row>"#,
                    r#"<row r="2"><c r="B2"><v>1</v></c></row><row r="7"><c r="C7"><v>7</v></c></row>"#
                )
                .into(),
                tail: concat!(
                    r#"<hyperlinks><hyperlink display="Docs" ref="A1" r:id="rIdL1"/><hyperlink ref="B2:B3" location="Other!A1" tooltip="Go &amp; see"/>"#,
                    r#"<hyperlink ref="A5" r:id="rIdL2"/><hyperlink ref="C7" r:id="rIdL3"/><hyperlink ref="D7" r:id="rIdL3"/></hyperlinks>"#
                )
                .into(),
                rels: vec![
                    link("rIdL1", "https://example.com/a?x=1&amp;y=2"),
                    link("rIdL2", "mailto:ada@example.com"),
                    link("rIdL3", "http://example.org/"),
                ],
                ..Default::default()
            },
            Sheet { name: "Other".into(), dimension: "A1".into(), rows: r#"<row r="1"><c r="A1"><v>5</v></c></row>"#.into(), ..Default::default() },
        ],
        ..Default::default()
    }
}

/// send_back is the range.set_hyperlink that writes h at the range at as
/// read shows it.
fn send_back(at: &str, h: &HyperlinkEntry) -> RangeSetHyperlink {
    RangeSetHyperlink {
        at: at_range(at),
        url: text(&h.url),
        location: text(&h.location),
        display: text(&h.display),
        tooltip: text(&h.tooltip),
    }
}

/// sendable reports whether link k of one sheet's list can be sent back as
/// one range.set_hyperlink that changes nothing: a link with a URL the op
/// refuses (file:, a relative path), without a url or location, with a
/// display or tooltip it refuses, or whose range meets another link's (two
/// links on one cell, or a crossing pair), is not.
fn sendable(all: &[HyperlinkEntry], k: usize) -> bool {
    let h = &all[k];
    let o = send_back(&h.at, h);
    let meets = |other: &HyperlinkEntry| {
        let b = at_range(&other.at);
        o.at.r1 <= b.r2 && b.r1 <= o.at.r2 && o.at.c1 <= b.c2 && b.c1 <= o.at.c2
    };
    let alone = !all
        .iter()
        .enumerate()
        .any(|(j, other)| j != k && meets(other));
    !(h.url.is_empty() && h.location.is_empty())
        && broken_rule("range.set_hyperlink", &o).is_none()
        && alone
}

/// hyperlinks_suite is the hyperlinks suite: range.set_hyperlink on every
/// sendable link read shows (its value the link without its range), and on
/// each worksheet's probe cell when no link covers it (no link: its write
/// is range.delete_hyperlink, a no-op). A link is varied by a new display
/// text, which keeps its relationship; the probe by an internal link to
/// its own sheet, which needs none: neither touches a part other than the
/// sheet (the untargeted law compares every other part).
fn hyperlinks_suite() -> Suite<'static, Option<HyperlinkEntry>, LawOp> {
    Suite {
        name: "hyperlinks".into(),
        read: Box::new(|path| {
            let mut out = Vec::new();
            for s in law_sheets(path)? {
                let all = &s.cells.hyperlinks;
                let target = |addr: String| Target {
                    part: s.part.clone(),
                    addr,
                };
                for (k, h) in all.iter().enumerate().filter(|(k, _)| sendable(all, *k)) {
                    out.push((
                        target(all[k].at.clone()),
                        Some(HyperlinkEntry {
                            at: String::new(),
                            ..h.clone()
                        }),
                    ));
                }
                let covered = |h: &HyperlinkEntry| {
                    let a = at_range(&h.at);
                    a.r2 == PROBE_ROW && a.c2 == PROBE_COL
                };
                if !all.iter().any(covered) {
                    out.push((target(probe_of(&s.name)), None));
                }
            }
            Ok(out)
        }),
        show: Box::new(|v| format!("{v:?}")),
        set: Box::new(|t, v| match v {
            None => law_op(RangeDeleteHyperlink {
                at: at_range(&t.addr),
            }),
            Some(h) => law_op(send_back(&t.addr, h)),
        }),
        vary: Box::new(|rng, t, cur| {
            let mut display = format!("law {}", rng.int_n(10000));
            let Some(cur) = cur else {
                let location = xlsx_model::cell(&at_range(&t.addr).sheet, 1, 1);
                return Some(HyperlinkEntry {
                    location,
                    display,
                    ..Default::default()
                });
            };
            if cur.display == display {
                display.push('+');
            }
            Some(HyperlinkEntry {
                display,
                ..cur.clone()
            })
        }),
        apply: Box::new(law_apply),
        refused: Box::new(|_| false),
        units: Rc::new(xlsx_edit::Units),
        owns: Box::new(|_, _| true),
        fail: Box::new(|| {
            let gone = "'dd no such sheet'!A1";
            law_op(RangeSetHyperlink {
                at: at_range(gone),
                location: text(gone),
                ..Default::default()
            })
        }),
        undo: None,
        sticky: None,
        budget: 3,
    }
}

/// The hyperlinks suite on the hyperlink workbook and on a workbook
/// without hyperlinks: every law, and at least one varied link and one
/// varied probe read back.
#[test]
fn laws_hyperlinks() {
    let rep = check_books(&hyperlinks_suite(), &[hl_book(), v2_book()], 31);
    let enough = rep.inverse_ok >= 4
        && rep.identity_plans == 2
        && rep.atomic_plans > 0
        && rep.sequence_pairs > 0;
    assert!(enough, "laws exercised too little: {rep:?}");
}

/// The suite's targets on the hyperlink workbook are its five links (C7
/// and D7 share a relationship but not a cell) and the two probes.
#[test]
fn laws_hyperlinks_targets() {
    let want = [
        "Budget!A1",
        "Budget!B2:B3",
        "Budget!A5",
        "Budget!C7",
        "Budget!D7",
        "Budget!XFD1048576",
        "Other!XFD1048576",
    ];
    assert_eq!(targets(&hyperlinks_suite(), &hl_book()), want);
}

/// Two link operations on one sheet: [a, b] equals [a] then [b], part for
/// part, and holds both changes. Go has no such case: the pairs its suite
/// draws, and so this one's, are on two sheets each, where the second
/// operation never meets the first one's edit.
#[test]
fn laws_hyperlinks_same_sheet_sequence() {
    let dir = TempDir::new();
    let src = hl_book().write(&dir, "in.xlsx").unwrap();
    let a = law_op(RangeSetHyperlink {
        at: at_range("Budget!B2:B3"),
        location: text("Other!A1"),
        display: text("first"),
        ..Default::default()
    });
    let b = law_op(RangeSetHyperlink {
        at: at_range("Budget!D3"),
        location: text("Other!A1"),
        display: text("second"),
        ..Default::default()
    });
    let parts = same_sequence(&src, &a, &b);
    let sheet = parts
        .iter()
        .find(|(name, _)| name.ends_with("/sheet1.xml"))
        .expect("the sheet both write")
        .1;
    let sheet = std::str::from_utf8(sheet).unwrap();
    assert!(
        sheet.contains(r#"display="first""#) && sheet.contains(r#"display="second""#),
        "a link is missing: {sheet}"
    );
}
