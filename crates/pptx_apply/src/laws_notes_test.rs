//! The speaker notes laws. A slide's notes, as read lists them, are a
//! harness suite: the target is the slide, the part written its notes
//! slide, whose body placeholder is the one unit it owns, and the value the
//! notes' HTML. Making a notes slide for a slide without one adds parts,
//! which the harness does not model, so those laws are checked over the
//! whole package.
use crate::deck_test::notes;
use crate::laws_slide_duplicate_test::duplicate_op;
use crate::laws_slide_test::*;
use crate::laws_test::*;
use laws::{Suite, Target, private};
use pptx_derive::{PML, is, read_ph};
use pptx_model::SlideInfo;

/// NOTES are the notes the inverse law varies to: plain, formatted and
/// several paragraphs (no links, which would add relationships to a part
/// the harness holds untargeted).
const NOTES: [&str; 3] = [
    "<p>Law notes</p>",
    "<p>First</p><p><b>Second</b> <i>line</i></p>",
    "<p>One</p><p></p><p>Three</p>",
];

/// notes_op is the slide.set_speaker_notes of a slide to html.
fn notes_op(slide: &str, html: &str) -> String {
    op("slide.set_speaker_notes", slide, &[("html", html.into())])
}

/// notes_suite is the speaker notes suite: every slide whose notes read
/// shows.
fn notes_suite(budget: usize) -> Suite<'static, String, String> {
    Suite {
        name: "slide notes".into(),
        read: Box::new(|path| {
            let (_p, deck) = open_read(path)?;
            let shown = deck.list()?.into_iter().filter(|s| s.notes.shown);
            Ok(shown
                .map(|s| {
                    (
                        Target {
                            part: s.notes.part,
                            addr: s.name,
                        },
                        s.notes.html,
                    )
                })
                .collect())
        }),
        show: Box::new(String::clone),
        set: Box::new(|t, v| notes_op(&t.addr, v)),
        vary: Box::new(|rng, _, cur| {
            let other: Vec<_> = NOTES.iter().filter(|v| *v != cur).collect();
            other[rng.int_n(other.len() as i64) as usize].to_string()
        }),
        apply: Box::new(apply_plan),
        refused: Box::new(refused),
        units: pptx_ops_edit::units(),
        owns: Box::new(|_, e| {
            read_ph(e).is_some_and(|ph| ph.type_ == "body")
                && is(e, PML, "sp")
                && is(e.parent(), PML, "spTree")
        }),
        fail: Box::new(failing),
        undo: None,
        sticky: None,
        budget,
    }
}

/// create_laws are the broken laws of the slide.set_speaker_notes to
/// NOTES[0] on slide i of a, which had no notes slide, that made b:
///
///   - read after write: the slide reads with the notes set, every other
///     slide's notes as before, and every slide reads;
///   - untargeted: only the content types and the slide's relationships
///     change, and the only new parts are a notes slide and its
///     relationships; in a deck without a notes master also the
///     presentation and its relationships, and a notes master with its
///     relationships and theme;
///   - the notes slide relates to the slide and the notes master, and the
///     slide to it, and no relationship dangles that did not.
fn create_laws(a: &Pkg, b: &Pkg, before: &[SlideInfo], i: usize) -> Vec<String> {
    let after = b.deck.list().unwrap();
    let made = after.get(i).map(|s| s.notes.clone()).unwrap_or_default();
    let mut want: Vec<_> = before.iter().map(|s| (&s.name, s.notes.clone())).collect();
    want[i].1 = pptx_model::Notes {
        part: made.part.clone(),
        html: NOTES[0].into(),
        shown: true,
        ..Default::default()
    };
    let got: Vec<_> = after.iter().map(|s| (&s.name, s.notes.clone())).collect();
    let mut errs = Vec::new();
    if got != want {
        errs.push(format!("the notes read {got:?}, want {want:?}"));
    }
    if !b.unread().is_empty() {
        errs.push(format!("unreadable: {:?}", b.unread()));
    }
    let (slide, notes) = (&before[i].part, &made.part);
    let mut may = vec![opc::CONTENT_TYPES_NAME.into(), opc::rels_name(slide)];
    let mut new = vec![opc::rels_name(notes), notes.clone()];
    if !a.keys().any(|k| k.contains("/notesmasters/")) {
        let pres = &a.deck.pres_part;
        may.extend([pres.clone(), opc::rels_name(pres)]);
        let master = b.keys().find(|k| k.starts_with("/ppt/notesmasters/n"));
        let Some(master) = master else {
            return vec!["no notes master".into()];
        };
        new.extend([master.clone(), opc::rels_name(master)]);
        new.extend(b.rels_from(master).into_values());
        errs.extend(one_more(a, b));
    }
    let may: Vec<String> = may.iter().map(|k| opc::part_key(k)).collect();
    errs.extend(untargeted(a, b, &may));
    errs.extend(new_dangling(a, b));
    let added: Vec<&String> = b.keys().filter(|k| !a.has(k)).collect();
    let mut new: Vec<String> = new.iter().map(|k| opc::part_key(k)).collect();
    new.sort();
    if added != new.iter().collect::<Vec<_>>() {
        errs.push(format!("new parts {added:?} for {notes}"));
    }
    let mine: Vec<String> = b.rels_from(notes).into_values().collect();
    let others: Vec<&String> = mine
        .iter()
        .filter(|to| **to != opc::part_key(slide))
        .collect();
    if mine.len() != 2 || others.len() != 1 || !b.has(others[0]) {
        errs.push(format!(
            "the notes slide's relationships {mine:?} do not name the slide and a notes master"
        ));
    }
    let mut back = b.rels_from(slide);
    let all = back.len();
    back.retain(|_, to| *to != opc::part_key(notes));
    if back.len() + 1 != all || back != a.rels_from(slide) {
        errs.push(format!(
            "the slide's relationships {:?} became {:?}",
            a.rels_from(slide),
            b.rels_from(slide)
        ));
    }
    errs
}

/// showing counts the slides of a deck whose notes read NOTES[0].
fn showing(p: &Pkg) -> usize {
    p.deck
        .list()
        .unwrap()
        .iter()
        .filter(|s| s.notes.shown && s.notes.html == NOTES[0])
        .count()
}

/// create_deck runs the laws of making a notes slide on the first slide of
/// the deck at src without one. "" there writes nothing; and with a
/// slide.duplicate or a slide.delete of the slide after it, [a, b] equals
/// [a] then [b], after which the copy shows the notes too, or the notes went
/// with the slide.
fn create_deck(src: &str, c: &mut Counts) {
    let doc = private(src);
    let read = Pkg::open(&doc.path).and_then(|p| p.deck.list().map(|list| (p, list)));
    // The parts of a deck with a member that does not decompress cannot be
    // compared.
    let Some((before, list)) = read.ok().filter(|(p, _)| p.bad.is_empty()) else {
        return c.add("notes unreadable", 1);
    };
    let Some(i) = list.iter().position(|s| s.notes.part.is_empty()) else {
        return;
    };
    let slide = &list[i].name;
    let was = laws::snapshot(&doc.path);
    apply_plan(&doc.path, &doc.path, &[notes_op(slide, "")])
        .unwrap_or_else(|e| panic!("{src}: no notes on {slide}: {e}"));
    was.same(&doc.path)
        .unwrap_or_else(|e| panic!("{src}: no notes on {slide}: {e}"));
    let set = notes_op(slide, NOTES[0]);
    let Some(after) = applied(&doc.path, &set, "notes", c) else {
        return;
    };
    holds(
        &format!("{src}: {set}"),
        &create_laws(&before, &after, &list, i),
    );
    c.add("notes created", 1);
    c.add("notes atomic", check_atomic(&doc.path, &set));
    let base = showing(&before);
    for (what, next, want) in [
        ("duplicate", duplicate_op(slide), base + 2),
        ("delete", delete_op(slide), base),
    ] {
        let Some(made) = sequenced(&doc.path, &set, &next) else {
            continue;
        };
        assert_eq!(
            showing(&made),
            want,
            "{src}: slides that show the notes after {set}, {next}"
        );
        assert_eq!(
            made.slides().contains(slide),
            what == "duplicate",
            "{src}: {slide} after {next}"
        );
        c.add(format!("notes sequenced {what}"), 1);
    }
}

/// deck runs the speaker notes laws on the deck at path.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let mut c = Counts::default();
    c.report(
        "slide notes",
        notes_suite(budget).check(path, path.len() as u64),
    );
    create_deck(path, &mut c);
    c
}

/// The speaker notes laws on the slide fixtures and the deck with notes.
#[test]
fn notes_laws() {
    let mut c = Counts::default();
    slide_fixtures()
        .iter()
        .chain([&notes()])
        .for_each(|path| c.merge(deck(path, 1000)));
    let bare = Pkg::open(&crate::deck_test::minimal()).unwrap();
    assert!(!bare.keys().any(|k| k.contains("notesmaster")));
    c.want(&[
        "slide notes identity_plans",
        "slide notes inverse_ok",
        "slide notes atomic_stages",
        "slide notes sequence_pairs",
    ]);
    c.want(&[
        "notes created",
        "notes atomic",
        "notes sequenced duplicate",
        "notes sequenced delete",
    ]);
}
