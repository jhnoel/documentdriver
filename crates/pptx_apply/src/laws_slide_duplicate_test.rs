//! The slide.duplicate laws. A copy adds parts, which the harness does not
//! model, and identity does not apply (a copy always adds a slide), so they
//! are checked over the whole package.
use crate::laws_slide_test::*;
use crate::laws_test::*;
use laws::private;
use std::collections::BTreeSet;

/// duplicate_op is the slide.duplicate of a slide.
pub(crate) fn duplicate_op(slide: &str) -> String {
    op("slide.duplicate", slide, &[])
}

/// blank_creation_ids is a view with the creation ids in its raw XML, which
/// a copy has new, replaced by *.
fn blank_creation_ids(view: &str) -> String {
    let (mut out, mut rest) = (String::new(), view);
    while let Some(i) = rest.find("creationId ") {
        let tag = &rest[i..];
        let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
        let value = [r#"id=\""#, r#"val=\""#]
            .iter()
            .filter_map(|a| tag.find(a).map(|at| i + at + a.len()))
            .min();
        let cut = value.unwrap_or(i + "creationId ".len());
        out += &rest[..cut];
        rest = &rest[cut..];
        if value.is_some() {
            out.push('*');
            rest = rest.trim_start_matches(|c| c != '"' && c != '\\');
        }
    }
    out + rest
}

/// slide_views are the full views of a slide's objects without the slide's
/// address and creation ids, so that a copy's equal its source's.
fn slide_views(p: &Pkg, part: &str) -> Vec<String> {
    let slide = p.deck.read_slide(part).unwrap();
    let options = pptx_view::Options {
        slide: slide.name.clone(),
        detail: pptx_view::FULL.into(),
        ..Default::default()
    };
    let view = |json: Vec<u8>| {
        blank_creation_ids(
            &String::from_utf8(json)
                .unwrap()
                .replace(&format!("\"{}/", slide.name), "\"slide/"),
        )
    };
    slide
        .objects
        .borrow()
        .iter()
        .map(|o| view(pptx_view::object_json(o, &options).unwrap()))
        .collect()
}

/// drawing_ids are the a16:creationId values of a part, none when it does
/// not parse.
fn drawing_ids(p: &Pkg, part: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if let Some(root) = ooxml_tree::parse(p.bytes(part))
        .ok()
        .and_then(|doc| doc.root())
    {
        root.walk(&mut |n| {
            out.extend(
                n.attr("id")
                    .filter(|_| n.local() == "creationId")
                    .map(|v| v.into_owned()),
            );
            true
        });
    }
    out
}

/// comment_authors are the parts of the presentation's comment authors,
/// which a copy with comments may change.
fn comment_authors(p: &Pkg) -> Vec<String> {
    let Ok(rels) = p.p.0.rels(&p.deck.pres_part) else {
        return Vec::new();
    };
    rels.by_type(ooxml_ctypes::REL_COMMENT_AUTHORS)
        .iter()
        .filter_map(|r| rels.target_part(r).ok())
        .map(|n| opc::part_key(&n))
        .collect()
}

/// new_parts_laws are the broken laws of the parts a copy added: each is
/// reached from the copy and from the package, only through the copy, and
/// is well formed with a content type; and the copy reaches nothing but
/// them and what the source reached.
fn new_parts_laws(a: &Pkg, b: &Pkg, source: &str, copy: &str) -> Vec<String> {
    let (from_copy, _) = b.reach(copy, "");
    let (from_root, _) = b.reach("/", "");
    let (without, _) = b.reach("/", &opc::part_key(copy));
    let (from_source, _) = a.reach(source, "");
    let types = b.p.0.content_types().unwrap();
    // A relationships part is no relationship's target.
    let new = b
        .parts
        .iter()
        .filter(|(k, _)| !a.has(k) && !k.ends_with(".rels"));
    let mut errs = Vec::new();
    for (k, (name, bytes)) in new {
        let broken = [
            (!from_copy.contains(k), "is not reached from the copy"),
            (!from_root.contains(k), "is not reached from the package"),
            (without.contains(k), "is reached without the copy"),
            (types.lookup(name).is_none(), "has no content type"),
            (
                b.p.0.is_xml(name) && ooxml_tree::parse(bytes).is_err(),
                "is not well formed",
            ),
        ];
        errs.extend(
            broken
                .iter()
                .filter(|(broken, _)| *broken)
                .map(|(_, what)| format!("new part {name} {what}")),
        );
    }
    errs.extend(
        from_copy
            .iter()
            .filter(|k| a.has(k) && !from_source.contains(*k))
            .map(|k| format!("the copy reaches {k}, which the source did not")),
    );
    errs
}

/// duplicate_laws are the broken laws of the slide.duplicate of slide s that
/// made b of a, with the copy called name:
///
///   - read after write: the slide list is a's with one new slide right
///     after s, whose address no slide of a has; every slide reads, and the
///     copy's objects read as s's do (full detail);
///   - untargeted: every part byte for byte, except the index parts and the
///     comment authors, and the presentation gains one relationship;
///   - part graph and integrity of the new parts (new_parts_laws), and no
///     a16:creationId of the copy is one of s's;
///   - no new dangling relationship: a relationship to a part b lacks
///     targets what one of a already did.
fn duplicate_laws(a: &Pkg, b: &Pkg, s: &str, name: &str) -> Vec<String> {
    let mut want = a.slides();
    let known = want.contains(&name.to_string());
    want.insert(want.iter().position(|x| x == s).unwrap() + 1, name.into());
    if known || b.slides() != want || !b.unread().is_empty() {
        return vec![format!(
            "slides {:?}, want {want:?} with {name} new; unreadable: {:?}",
            b.slides(),
            b.unread()
        )];
    }
    let (source, copy) = (
        a.deck.resolve_slide(s).unwrap(),
        b.deck.resolve_slide(name).unwrap(),
    );
    let may = [a.index_parts(), comment_authors(a)].concat();
    let mut errs = [untargeted(a, b, &may), new_parts_laws(a, b, &source, &copy)].concat();
    errs.extend(one_more(a, b));
    let (shown, was) = (slide_views(b, &copy), slide_views(a, &source));
    if shown != was {
        errs.push(format!(
            "the copy reads\n{}\nthe source\n{}",
            shown.join("\n"),
            was.join("\n")
        ));
    }
    let dangled: BTreeSet<&str> = a.dangling().into_iter().map(|(_, _, to)| to).collect();
    errs.extend(
        b.dangling()
            .iter()
            .filter(|(_, _, to)| !dangled.contains(to))
            .map(|d| format!("a relationship targets a missing part: {d:?}")),
    );
    let kept = &drawing_ids(a, &source) & &drawing_ids(b, &copy);
    errs.extend(
        kept.iter()
            .map(|id| format!("the copy keeps a16:creationId {id}")),
    );
    errs
}

/// writable_object is the id of the first object of a slide that object.set
/// may rename: a shape, connector, picture or group.
fn writable_object(p: &Pkg, slide: &str) -> Option<String> {
    let slide = p.deck.read_slide(&p.deck.resolve_slide(slide).ok()?).ok()?;
    let objects = slide.objects.borrow();
    objects
        .iter()
        .find(|o| o.kind != pptx_model::OTHER)
        .map(|o| o.id.clone())
}

/// deck runs the slide.duplicate laws on the first and the last slide of the
/// deck at src, one plan each, and those of a plan that goes on with an
/// object.set on the copy.
pub(crate) fn deck(src: &str, _budget: usize) -> Counts {
    let (mut c, doc) = (Counts::default(), private(src));
    let Ok(before) = Pkg::open(&doc.path) else {
        c.add("slide.duplicate unreadable", 1);
        return c;
    };
    let mut atomic = false;
    for s in ends(&before.slides()) {
        let copy = duplicate_op(&s);
        let Some(after) = applied(&doc.path, &copy, "slide.duplicate", &mut c) else {
            continue;
        };
        let i = before.slides().iter().position(|x| *x == s).unwrap();
        let name = after.slides().get(i + 1).cloned().unwrap_or_default();
        holds(
            &format!("{src}: {copy}"),
            &duplicate_laws(&before, &after, &s, &name),
        );
        c.add("slide.duplicate ok", 1);
        c.add(
            "slide.duplicate new parts",
            after.keys().filter(|k| !before.has(k)).count(),
        );
        if !std::mem::replace(&mut atomic, true) {
            c.add("slide.duplicate atomic", check_atomic(&doc.path, &copy));
        }
        if let Some(id) = writable_object(&before, &s) {
            let rename = op(
                "object.set",
                &format!("{name}/{id}"),
                &[("name", "Copied".into())],
            );
            c.add(
                "slide.duplicate sequenced",
                sequenced(&doc.path, &copy, &rename).iter().len(),
            );
        }
    }
    c
}

/// The slide.duplicate laws on the slide fixtures.
#[test]
fn slide_duplicate_laws() {
    let mut c = Counts::default();
    slide_fixtures()
        .iter()
        .for_each(|path| c.merge(deck(path, 1000)));
    c.want(&[
        "slide.duplicate ok",
        "slide.duplicate new parts",
        "slide.duplicate atomic",
        "slide.duplicate sequenced",
    ]);
}
