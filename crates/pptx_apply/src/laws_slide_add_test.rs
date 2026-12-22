//! The slide.add laws. A new slide adds parts, which the harness does not
//! model, and identity does not apply (an add always adds a slide), so they
//! are checked over the whole package.
use crate::deck_test::slides_layouts;
use crate::laws_slide_test::*;
use crate::laws_test::*;
use laws::private;
use ooxml_ctypes::CT_APPLICATION_VND_OPENXMLFORMATS_OFFICEDOCUMENT_PRESENTATIONML_SLIDE_XML as SLIDE_TYPE;
use pptx_derive::PhRef;
use pptx_model::LayoutInfo;

/// add_op is the slide.add from a layout.
fn add_op(l: &LayoutInfo) -> String {
    format!(
        r#"{{"op":"slide.add","layout":{}}}"#,
        q(&short_name_of(&l.part))
    )
}

/// has_text reports whether a new slide's placeholder has a text body, as
/// PowerPoint writes them (python-pptx's ph-unpopulated-placeholders.pptx).
fn has_text(ph: &PhRef) -> bool {
    !["pic", "media", "tbl", "chart", "dgm", "clipArt"].contains(&&*ph.type_)
}

/// layouts_json are the layouts as the deck summary shows them.
fn layouts_json(p: &Pkg) -> Vec<u8> {
    let (layouts, omitted) = p.deck.layouts();
    pptx_view::slide_list(&[], &layouts, &Default::default(), &omitted, "").unwrap()
}

/// objects_laws are the broken laws of what a new slide shows: the
/// placeholders the layout lists, in order, with ids s2, s3, ..., those
/// that take text empty.
fn objects_laws(b: &Pkg, part: &str, l: &LayoutInfo) -> Vec<String> {
    let slide = b.deck.read_slide(part).unwrap();
    let objects = slide.objects.borrow();
    let mut errs = Vec::new();
    if objects.len() != l.placeholders.len() {
        errs.push(format!(
            "the new slide has {} objects, the layout lists {} placeholders",
            objects.len(),
            l.placeholders.len()
        ));
    }
    for (i, (o, ph)) in objects.iter().zip(&l.placeholders).enumerate() {
        let options = pptx_view::Options {
            slide: slide.name.clone(),
            ..Default::default()
        };
        let json = String::from_utf8(pptx_view::object_json(o, &options).unwrap()).unwrap();
        let same =
            o.ph.as_ref()
                .is_some_and(|p| p.type_ == ph.type_ && p.idx == ph.idx);
        if o.id != format!("s{}", i + 2) || !same {
            errs.push(format!(
                "object {i} is {json}, want placeholder {ph:?} as s{}",
                i + 2
            ));
        }
        let want = if has_text(ph) {
            r#""html":"<p></p>""#
        } else {
            ""
        };
        if json.contains(r#""html":"#) != has_text(ph) || !json.contains(want) {
            errs.push(format!("object {} text: {json}", o.id));
        }
    }
    errs
}

/// add_laws are the broken laws of the slide.add from layout l that made b
/// of a:
///
///   - read after write: the slide list gains the slide at the end, under a
///     new address, every slide that read still reads, the new slide shows
///     the layout's placeholders and the layouts read the same;
///   - untargeted: every part but the index parts byte for byte, and the
///     presentation gains one relationship;
///   - part graph: the slide and its relationships are the only new parts,
///     its one relationship is to the layout, and it reaches nothing the
///     layout did not;
///   - no new dangling relationship;
///   - integrity: the new part is well formed, with the slide content type
///     and creation ids no part of a holds.
fn add_laws(a: &Pkg, b: &Pkg, l: &LayoutInfo) -> Vec<String> {
    let (before, after) = (a.slides(), b.slides());
    let Some((name, _)) = after
        .split_last()
        .filter(|(name, old)| *old == before && !before.contains(name))
    else {
        return vec![format!("slides {after:?} from {before:?}")];
    };
    let part = b.deck.resolve_slide(name).unwrap();
    let mut errs = [
        objects_laws(b, &part, l),
        untargeted(a, b, &a.index_parts()),
        new_dangling(a, b),
    ]
    .concat();
    errs.extend(one_more(a, b));
    let old = a.unread();
    errs.extend(
        b.unread()
            .into_iter()
            .filter(|(s, _)| !old.contains_key(s))
            .map(|(s, why)| format!("{s} does not read after the add: {why}")),
    );
    if layouts_json(a) != layouts_json(b) {
        errs.push("the layouts read differently".into());
    }
    let key = opc::part_key(&part);
    let added: Vec<&String> = b.keys().filter(|k| !a.has(k)).collect();
    if added != [&opc::part_key(&opc::rels_name(&part)), &key] {
        errs.push(format!("new parts {added:?}"));
    }
    let rels = b.rels_from(&part);
    if !rels
        .iter()
        .eq([(&"rId1".to_string(), &opc::part_key(&l.part))])
    {
        errs.push(format!(
            "the new slide's relationships {rels:?}, want rId1 to {}",
            l.part
        ));
    }
    let more = &b.reach(&part, "").0 - &a.reach(&l.part, "").0;
    if !more.iter().eq([&key]) {
        errs.push(format!(
            "the new slide reaches {more:?}, which the layout does not"
        ));
    }
    let content_type = b.p.0.content_types().unwrap().lookup(&part);
    if content_type.as_deref() != Some(SLIDE_TYPE) {
        errs.push(format!("the new slide's content type is {content_type:?}"));
    }
    errs.extend(
        creation_ids(b, &part)
            .into_iter()
            .filter(|id| holds_text(a, id))
            .map(|id| format!("creation id {id} is in the input")),
    );
    errs
}

/// creation_ids are the creation ids in a part.
fn creation_ids(p: &Pkg, part: &str) -> Vec<String> {
    let doc = ooxml_tree::parse(p.bytes(part)).unwrap_or_else(|e| panic!("{part}: {e}"));
    let mut out = Vec::new();
    doc.root().unwrap().walk(&mut |n| {
        if n.local() == "creationId" {
            out.extend(
                ["id", "val"]
                    .iter()
                    .filter_map(|k| n.attr(k))
                    .map(|v| v.into_owned()),
            );
        }
        true
    });
    out
}

/// holds_text reports whether any part's bytes contain s.
fn holds_text(p: &Pkg, s: &str) -> bool {
    p.parts
        .values()
        .any(|(_, b)| b.windows(s.len()).any(|w| w == s.as_bytes()))
}

/// add_targets are the layouts to add a slide from: every one, or the first
/// and the first of type title.
fn add_targets(layouts: Vec<LayoutInfo>, every: bool) -> Vec<LayoutInfo> {
    let title = layouts
        .iter()
        .position(|l| l.has_type && l.type_ == "title");
    layouts
        .into_iter()
        .enumerate()
        .filter(|(i, _)| every || *i == 0 || Some(*i) == title)
        .map(|(_, l)| l)
        .collect()
}

/// deck runs the slide.add laws on the deck at src, also those of a plan
/// that goes on with an object.add or a text.set on the new slide.
pub(crate) fn deck(src: &str, budget: usize) -> Counts {
    let (mut c, doc) = (Counts::default(), private(src));
    let Ok(before) = Pkg::open(&doc.path) else {
        c.add("slide.add unreadable", 1);
        return c;
    };
    let mut atomic = false;
    for l in add_targets(before.deck.layouts().0, thorough(budget)) {
        let add = add_op(&l);
        let Some(after) = applied(&doc.path, &add, "slide.add", &mut c) else {
            continue;
        };
        holds(&format!("{src}: {add}"), &add_laws(&before, &after, &l));
        c.add("slide.add ok", 1);
        c.add("slide.add placeholders", l.placeholders.len());
        if !std::mem::replace(&mut atomic, true) {
            c.add("slide.add atomic", check_atomic(&doc.path, &add));
        }
        let name = after.slides().pop().unwrap();
        let shape = [
            ("kind", "shape".into()),
            ("name", "New".into()),
            ("geom", "rect".into()),
            ("box", raw("[10,10,50,50]")),
        ];
        let text = l.placeholders.iter().position(has_text).map(|k| {
            op(
                "text.set",
                &format!("{name}/s{}", k + 2),
                &[("html", "Added".into())],
            )
        });
        for (what, next) in [
            ("object.add", Some(op("object.add", &name, &shape))),
            ("text.set", text),
        ] {
            let made = next.and_then(|next| sequenced(&doc.path, &add, &next));
            c.add(format!("slide.add sequenced {what}"), made.iter().len());
        }
    }
    c
}

/// The slide.add laws on every layout of the slide fixtures and of the deck
/// with more layouts.
#[test]
fn slide_add_laws() {
    let mut c = Counts::default();
    slide_fixtures()
        .iter()
        .chain([&slides_layouts()])
        .for_each(|path| c.merge(deck(path, 1000)));
    c.want(&[
        "slide.add ok",
        "slide.add placeholders",
        "slide.add atomic",
        "slide.add sequenced object.add",
        "slide.add sequenced text.set",
    ]);
}
