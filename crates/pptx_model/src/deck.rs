use crate::*;
use gostd::fmt::q;
use ooxml_tree::Document;
use ooxml_tree::Node;
use pptx_derive::{DML, PML, REL, attr_ns, child, is};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Deck gives read access to a presentation's slides.
#[derive(Clone)]
pub struct Deck {
    pub(crate) pkg: Rc<opc::Package>,
    /// PresPart is the presentation part name.
    pub pres_part: String,
    pub pres: Document,
    /// W, H are the slide size in EMU (p:sldSz); zero if not derived, with
    /// the reason in Omitted.
    pub w: f64,
    pub h: f64,
    /// Omitted lists presentation-level omissions; every slide read
    /// repeats them.
    pub omitted: Vec<Omission>,
    /// Slides are the slide part names in presentation order.
    pub slides: Vec<String>,
    /// Package are notes on the package itself (a defective content
    /// types stream), which the deck summary shows; Omitted repeats them.
    pub package: Vec<Omission>,
    /// Unlisted are the entries of the presentation's slide list that
    /// name no slide part of the package, each left out of Slides with
    /// the reason (Readable reports them).
    pub unlisted: Vec<Omission>,
    /// by part name, once read
    pub(crate) media: RefCell<std::collections::BTreeMap<String, Rc<MediaFacts>>>,
}

impl Deck {
    /// mediaFacts reads a media part's content type and the facts its bytes
    /// give, once per part.
    pub(crate) fn media_facts(&self, name: &str) -> gostd::Result<Rc<MediaFacts>> {
        if let Some(m) = self.media.borrow().get(name) {
            return Ok(m.clone());
        }
        let pt = self.pkg.part(name)?;
        let media = pt.facts(pptx_derive::read_media)?;
        let m = Rc::new(MediaFacts {
            type_: pt.content_type()?,
            media,
            sum: Sum::Of(pt),
        });
        self.media.borrow_mut().insert(name.to_string(), m.clone());
        Ok(m)
    }
}

/// relType reports whether a relationship's type t is want (a ctypes.Rel
/// constant) in the transitional or the strict vocabulary.
pub(crate) fn rel_type(t: &str, want: &str) -> bool {
    ooxml_ctypes::is(t, want)
}

/// OpenDeck locates the presentation part and reads the slide list. A
/// package without a readable presentation part is an
/// *opc.MainPartError (Open lists the other failures).
pub fn open_deck(p: &Rc<opc::Package>) -> gostd::Result<Rc<Deck>> {
    let (pres_part, pres) = presentation(p)?;
    let mut d = Deck {
        pkg: p.clone(),
        pres_part,
        pres,
        w: 0.0,
        h: 0.0,
        omitted: Vec::new(),
        slides: Vec::new(),
        package: Vec::new(),
        unlisted: Vec::new(),
        media: RefCell::default(),
    };
    if let Err(err) = p.registers_types() {
        // A content types stream that is missing, not well formed or
        // under another root is the input's defect: the deck is read,
        // with a note (contract section 10), as xlsx does.
        let detail = match err.with_as(opc::ContentTypesError::detail) {
            Some(detail) if !err.is(&opc::err_limit()) => detail,
            _ => return Err(err),
        };
        let x = Omission {
            prop: opc::CONTENT_TYPES_NAME[1..].to_string(),
            reason: (detail + ": no content type is read from it").into(),
        };
        d.omitted.push(x.clone());
        d.package.push(x);
    }
    let size = |reason: String| Omission {
        prop: "size".to_string(),
        reason: reason.into(),
    };
    let root = root_of(d.pres);
    match child(root, PML, "sldSz") {
        None => d
            .omitted
            .push(size("presentation has no p:sldSz".to_string())),
        Some(sz) => match (
            pptx_derive::attr_emu(sz, "cx"),
            pptx_derive::attr_emu(sz, "cy"),
        ) {
            (Ok(cx), Ok(cy)) => (d.w, d.h) = (cx.0 as f64, cy.0 as f64),
            (cx, cy) => {
                let errs: Vec<String> = [cx.err(), cy.err()]
                    .into_iter()
                    .flatten()
                    .map(|e| e.to_string())
                    .collect();
                d.omitted.push(size(errs.join("\n")));
            }
        },
    }
    let prels = p.rels(&d.pres_part)?;
    let Some(lst) = child(root, PML, "sldIdLst") else {
        return Ok(Rc::new(d));
    };
    let pres = d.pres_part.clone();
    // The relationships name the slides: without them, as with ones that
    // cannot be read, there is no deck.
    if !p.has(&prels.name())
        && lst
            .elements_seq()
            .any(|id| attr_ns(id, REL, "id").is_some())
    {
        return Err(gostd::errorf!(
            "{} is not in the package, so no slide the presentation lists can be found",
            prels.name()
        ));
    }
    for id in lst.elements_seq() {
        let Some(rid) = attr_ns(id, REL, "id") else {
            continue;
        };
        let Some(r) = prels.get(&rid) else {
            let reason = format!(
                "the slide list names relationship {rid}, which the presentation's relationships do not have"
            );
            d.unlisted.push(Omission {
                prop: pres.clone(),
                reason: reason.into(),
            });
            continue;
        };
        let name = match prels.target_part(&r) {
            Ok(name) => name,
            Err(err) => {
                let reason = format!(
                    "the slide list's relationship {rid} names no part: {}",
                    cli::explain(&err)
                );
                d.unlisted.push(Omission {
                    prop: pres.clone(),
                    reason: reason.into(),
                });
                continue;
            }
        };
        if !p.has(&name) {
            let reason = format!("{name} is not in the package, though the presentation lists it");
            d.unlisted.push(Omission {
                prop: short_name(&name),
                reason: reason.into(),
            });
            continue;
        }
        d.slides.push(name);
    }
    Ok(Rc::new(d))
}

/// ShortName is a slide part's short name: /ppt/slides/slide3.xml -> slide3.
pub fn short_name(part: &str) -> String {
    let base = gostd::path::base(part);
    base.strip_suffix(".xml").unwrap_or(base).to_string()
}

impl Deck {
    /// ResolveSlide maps a slide argument (slide3, slide3.xml,
    /// ppt/slides/slide3.xml or /ppt/slides/slide3.xml) to a part name.
    pub fn resolve_slide(&self, arg: &str) -> gostd::Result<String> {
        let mut cands = vec![arg.to_string(), format!("/{arg}")];
        if !arg.contains('/') {
            let mut base = arg.to_string();
            if !base.ends_with(".xml") {
                base += ".xml";
            }
            let dir = gostd::path::dir(&first_or(&self.slides, "/ppt/slides/x.xml"));
            cands.push(gostd::path::join(&[&dir, &base]));
            cands.push(format!("/ppt/slides/{base}"));
        }
        for c in &cands {
            for s in &self.slides {
                if gostd::strings::equal_fold(c, s) {
                    return Ok(s.clone());
                }
            }
        }
        Err(gostd::errorf!(
            "no slide {} in the presentation's slide list",
            q(arg)
        ))
    }
}

/// firstOr returns the first slide part, or d when empty.
pub(crate) fn first_or(s: &[String], d: &str) -> String {
    s.first().map_or(d, String::as_str).to_string()
}

impl Deck {
    /// content_box returns the box of the first content placeholder (one that
    /// takes a table) of the layout of the slide with the given part name, its
    /// own or its master's; None without one, or when it cannot be read.
    pub fn content_box(&self, slide: &str) -> Option<geom::GeomBox> {
        let tree = |doc| pptx_derive::path(root_of(doc), PML, &["cSld", "spTree"]);
        let (name, layout) = self.related(slide, ooxml_ctypes::REL_SLIDE_LAYOUT).ok()?;
        let (_, master) = self.related(&name, ooxml_ctypes::REL_SLIDE_MASTER).ok()?;
        let master = pptx_derive::Placeholders::of(tree(master));
        pptx_derive::new_slide_placeholders(root_of(layout))
            .into_iter()
            .find_map(|sp| {
                let ph = pptx_derive::read_ph(sp).filter(|ph| ph.eff_type() == "obj")?;
                [Some(sp), master.find(&ph)]
                    .into_iter()
                    .flatten()
                    .find_map(|sp| pptx_derive::read_xfrm(pptx_derive::xfrm_elem(sp)).ok())
            })
            .map(|x| geom::GeomBox {
                x: x.x.0 as f64,
                y: x.y.0 as f64,
                w: x.w.0 as f64,
                h: x.h.0 as f64,
                ..Default::default()
            })
    }

    /// partTree loads a part related to src by a relationship of type want (a
    /// ctypes.Rel constant, either vocabulary).
    pub(crate) fn related(
        &self,
        src: &str,
        want: &str,
    ) -> gostd::Result<(String, Option<Document>)> {
        let rels = self.pkg.rels(src)?;
        for r in rels.all() {
            if rel_type(&r.type_, want) && !r.external() {
                let name = rels.target_part(&r)?;
                let doc = self.pkg.part(&name)?.tree()?;
                return Ok((name, Some(doc)));
            }
        }
        Ok((String::new(), None))
    }
}

/// SlideInfo summarises one slide for the list mode.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideInfo {
    /// Index is the slide's 1-based place in presentation order.
    pub index: i64,
    pub part: String,
    pub name: String,
    pub title: String,
    pub objects: i64,
    /// Notes are the slide's speaker notes (Notes.Part "" when it has
    /// none).
    pub notes: Notes,
    /// Unreadable is set when the slide part cannot be read: only
    /// Index, Part and Name are derived.
    pub unreadable: bool,
}

impl Deck {
    /// List reads every slide and summarises it; it fails on the first slide
    /// that cannot be read.
    pub fn list(&self) -> gostd::Result<Vec<SlideInfo>> {
        let mut out = Vec::new();
        let mut infos = SlideInfos::new(self);
        for (i, s) in self.slides.iter().enumerate() {
            let mut info = infos.of(s)?;
            info.index = i as i64 + 1;
            out.push(info);
        }
        Ok(out)
    }

    /// Readable reads every slide and summarises it as List does, except
    /// that a slide that cannot be read (a damaged zip member, XML that is
    /// not well formed) is left out, with an omission at its short name
    /// saying why (contract section 10); the others keep their presentation
    /// index. The package's own notes (Package) and the slide list's
    /// entries that name no slide part (Unlisted) come first among the
    /// omissions.
    pub fn readable(&self) -> (Vec<SlideInfo>, Vec<Omission>) {
        let mut out = Vec::new();
        let mut om = [self.package.as_slice(), self.unlisted.as_slice()].concat();
        let mut infos = SlideInfos::new(self);
        for (i, s) in self.slides.iter().enumerate() {
            match infos.of(s) {
                Ok(mut info) => {
                    info.index = i as i64 + 1;
                    out.push(info);
                }
                Err(err) => om.push(Omission {
                    prop: short_name(s),
                    reason: cli::explain(&err).into(),
                }),
            }
        }
        (out, om)
    }

    /// Info reads one slide part and summarises it as List does.
    pub fn info(&self, part: &str) -> gostd::Result<SlideInfo> {
        let sl = self
            .read_slide(part)
            .map_err(|err| gostd::errorf!(wrap err; "{part}: {err}"))?;
        let notes = self
            .notes(part)
            .map_err(|err| gostd::errorf!(wrap err; "{part}: {err}"))?;
        let objects = get(&sl.objects);
        let title = objects.iter().find_map(|o| match (&o.ph, o.node) {
            (Some(ph), Some(node)) if ph.type_ == "title" || ph.type_ == "ctrTitle" => {
                Some(plain_text(node))
            }
            _ => None,
        });
        Ok(SlideInfo {
            part: part.to_string(),
            name: sl.name.clone(),
            title: title.unwrap_or_default(),
            objects: objects.len() as i64,
            notes,
            ..Default::default()
        })
    }
}

/// slideInfos gives the Info of slide parts, reading each part once however
/// often the slide list names it.
struct SlideInfos<'a> {
    d: &'a Deck,
    seen: HashMap<&'a str, gostd::Result<SlideInfo>>,
}

impl<'a> SlideInfos<'a> {
    /// new has read no part of d yet.
    fn new(d: &'a Deck) -> Self {
        let seen = HashMap::new();
        SlideInfos { d, seen }
    }

    /// of returns Info's result for part.
    fn of(&mut self, part: &'a str) -> gostd::Result<SlideInfo> {
        let read = || self.d.info(part);
        self.seen.entry(part).or_insert_with(read).clone()
    }
}

/// plainText is the text of an object's paragraphs, joined by spaces.
pub(crate) fn plain_text(n: Node) -> String {
    let Some(body) = child(n, PML, "txBody") else {
        return String::new();
    };
    let mut paras = Vec::new();
    for p in body.elements_seq() {
        if !is(p, DML, "p") {
            continue;
        }
        let mut b = String::new();
        p.walk(&mut |e: Node| {
            if is(e, DML, "t") {
                b += &e.text();
            }
            true
        });
        let s = gostd::strings::trim_space(&b);
        if !s.is_empty() {
            paras.push(s.to_string());
        }
    }
    paras.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_names() {
        for (part, want) in [
            ("/ppt/slides/slide3.xml", "slide3"),
            ("slide3", "slide3"),
            ("/a/b.bin", "b.bin"),
            ("", "."),
        ] {
            assert_eq!(short_name(part), want, "{part:?}");
        }
    }
}
