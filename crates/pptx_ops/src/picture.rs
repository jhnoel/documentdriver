use crate::*;
use gostd::fmt::q;
use gostd::strconv::itoa;
use gostd::{Result, bail, errorf};
use ooxml_tree::Kind;
use pptx_derive::{DML, PML, REL, attr_ns, child, is};
use pptx_ops_edit::Handle;
use pptx_ops_prop::{Codec, err_not_derived, set};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

impl Tx {
    /// writePicture writes a picture's fields: the image and svg parts, then
    /// crop, fit and fill rectangle, then locks. Each goes through its codec,
    /// so a value written as shown is a no-op that touches no XML.
    pub(crate) fn write_picture(self: &Rc<Self>, h: &Handle, p: &PictureFields) -> Result<()> {
        if h.kind() != "pic" {
            bail!(
                "{}: only for pictures, not a {}",
                p.field(),
                pptx_ops_edit::kind_name(&h.kind())
            );
        }
        if p.image.set || p.svg.set {
            self.write_media(h, p)?;
        }
        if p.crop.set || p.fit.set || p.fill_rect.set {
            let c = pptx_ops_prop::pic_fill();
            let cur = (c.read)(h, 0);
            let Some(mut want) = cur.get() else {
                let e = err_not_derived();
                bail!(wrap e; "crop: {e}: {}", cur.reason());
            };
            if p.crop.set {
                let sides = sides_over(&p.crop.v, want.crop)
                    .map_err(|err| errorf!(wrap err; "crop: {err}"))?;
                check_room("crop", want.crop, sides)?;
                want.crop = Some(sides);
            }
            if p.fit.set {
                // A new stretch is written as PowerPoint writes an uncropped
                // picture's: with an empty a:fillRect, unless one is given.
                if p.fit.v == "stretch" && want.fit != "stretch" {
                    want.fill_rect = Some([0; 4]);
                }
                want.fit = p.fit.v.clone();
            }
            if p.fill_rect.set {
                let sides = sides_over(&p.fill_rect.v, want.fill_rect)
                    .map_err(|err| errorf!(wrap err; "fill_rect: {err}"))?;
                check_room("fill_rect", want.fill_rect, sides)?;
                want.fill_rect = Some(sides);
            }
            set(h, &c, &want)?;
        }
        if p.locks.set {
            let c = pptx_ops_prop::locks();
            let cur = (c.read)(h, 0);
            let Some(have) = cur.get() else {
                let e = err_not_derived();
                bail!(wrap e; "locks: {e}: {}", cur.reason());
            };
            let mut on: BTreeMap<String, bool> = have.into_iter().map(|n| (n, true)).collect();
            for (k, v) in &p.locks.v {
                if let Some(name) = lock_name(k) {
                    on.insert(name, *v);
                }
            }
            set(h, &c, &pptx_derive::true_locks(&on))?;
        }
        Ok(())
    }

    /// writeMedia sets the image and svg parts. A value equal to what is shown
    /// changes nothing. Otherwise it names a part of the deck or a local file,
    /// whose bytes go into a media part (an existing part with the same bytes
    /// and content type, else a new one); the blip then embeds that part
    /// through a relationship from the slide, and a relationship or media part
    /// the picture no longer uses is removed when nothing else refers to it.
    pub(crate) fn write_media(self: &Rc<Self>, h: &Handle, p: &PictureFields) -> Result<()> {
        let slide = h.ref_().part();
        let refs = Rc::new(MediaRefs {
            t: self.clone(),
            slide: slide.clone(),
        });
        let (img, svg) = (pptx_ops_prop::image(refs.clone()), pptx_ops_prop::svg(refs));
        let cur_svg = (svg.read)(h, 0).get().unwrap_or_default();
        if p.image.set
            && !p.svg.set
            && !cur_svg.is_empty()
            && (img.read)(h, 0).get().as_ref() != Some(&p.image.v)
        {
            bail!(
                "image: the picture shows svg {cur_svg}, whose fallback image is replaced; give svg too (a new SVG, {cur_svg} to keep it, or none)"
            );
        }
        let old = self.embedded(h);
        let fields: [(&Opt<String>, &Codec<String>, &str); 2] =
            [(&p.image, &img, "raster"), (&p.svg, &svg, "svg")];
        for (field, c, format) in fields {
            if !field.set {
                continue;
            }
            let mut want = field.v.clone();
            if format == "svg" && want == "none" {
                want.clear();
            }
            if (c.read)(h, 0)
                .get()
                .is_some_and(|cur| (c.show)(&cur) == (c.show)(&want))
            {
                continue;
            }
            if !want.is_empty() {
                want = self
                    .media_part(&want, format)
                    .map_err(|err| errorf!(wrap err; "{}: {err}", c.name))?;
            }
            set(h, c, &want)?;
        }
        self.release(&slide, &old)
    }

    /// embedded lists the relationship ids the object's pictures embed (the
    /// blip and the SVG blip of every p:pic in it, itself, the children of a
    /// group and every mc:AlternateContent branch included), in every branch.
    pub(crate) fn embedded(&self, h: &Handle) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0..h.branches() {
            h.elem(i).walk(&mut |n| {
                if !is(n, PML, "pic") {
                    return true;
                }
                let Some(blip) = child(child(n, PML, "blipFill"), DML, "blip") else {
                    return true;
                };
                out.extend(attr_ns(blip, REL, "embed"));
                out.extend(pptx_derive::svg_blip(blip).and_then(|sb| attr_ns(sb, REL, "embed")));
                true
            });
        }
        out
    }
}

/// mediaRefs resolves relationships of one slide for the picture codecs.
#[derive(Clone)]
pub(crate) struct MediaRefs {
    pub(crate) t: Rc<Tx>,
    pub(crate) slide: String,
}

impl pptx_ops_prop::MediaRefs for MediaRefs {
    /// Target implements prop.MediaRefs.
    fn target(&self, rid: &str) -> Option<String> {
        let rels = self.t.pkg.rels(&self.slide).ok()?;
        let r = rels.get(rid).filter(|r| !r.external())?;
        rels.target_part(&r).ok()
    }

    /// Embed implements prop.MediaRefs: the slide's image relationship to part
    /// if it has one (as PowerPoint shares one between pictures of the same
    /// image), else a new one with the next free id, of the image
    /// relationship type the slide's own relationships use.
    fn embed(&self, part: &str) -> Result<String> {
        if !self.t.pkg.has(part) {
            bail!("no part {part}");
        }
        let rels = self.t.pkg.rels(&self.slide)?;
        for r in rels.all() {
            if r.external() || !ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_IMAGE) {
                continue;
            }
            if rels
                .target_part(&r)
                .is_ok_and(|tp| gostd::strings::equal_fold(&tp, part))
            {
                return Ok(r.id);
            }
        }
        let typ = image_rel_type(&rels)?;
        self.t.ws.declare_part(&rels.name());
        self.t.ws.declare_part(opc::CONTENT_TYPES_NAME);
        rels.add(&typ, &rel_target(&self.slide, part), false)
    }
}

/// imageRelType returns the image relationship type in the slide's own
/// namespace (transitional or strict): that of an image relationship the
/// slide has, else its layout relationship's with image for slideLayout.
pub(crate) fn image_rel_type(rels: &opc::Rels) -> Result<String> {
    let all = rels.all();
    if let Some(r) = all
        .iter()
        .find(|r| ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_IMAGE))
    {
        return Ok(r.type_.clone());
    }
    for r in &all {
        if ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_SLIDE_LAYOUT)
            && let Some(typ) = ooxml_ctypes::rebase(&r.type_, ooxml_ctypes::REL_IMAGE)
        {
            return Ok(typ.to_string());
        }
    }
    bail!(
        "the image relationship type is not derivable: the slide has no image or layout relationship"
    )
}

/// relTarget is part relative to the slide's folder, as PowerPoint writes
/// targets ("../media/image3.png").
pub(crate) fn rel_target(slide: &str, part: &str) -> String {
    let dir = gostd::path::dir(slide);
    let dir = dir.trim_matches('/');
    let from: Vec<&str> = if dir.is_empty() {
        Vec::new()
    } else {
        dir.split('/').collect()
    };
    let to: Vec<&str> = part.strip_prefix('/').unwrap_or(part).split('/').collect();
    let mut i = 0;
    while i < from.len() && i < to.len() - 1 && from[i] == to[i] {
        i += 1;
    }
    "../".repeat(from.len() - i) + &to[i..].join("/")
}

impl Tx {
    /// mediaPart returns the part holding the image a plan names: a part of
    /// the deck (its name as the views show it) whose bytes are in the wanted
    /// format, or a local file whose bytes are, which is stored as a media
    /// part. format is "raster" (PNG, JPEG or GIF) or "svg".
    pub(crate) fn media_part(&self, v: &str, format: &str) -> Result<String> {
        let name = if v.starts_with('/') {
            v.to_string()
        } else {
            format!("/{v}")
        };
        let in_deck = v.starts_with('/') && self.pkg.has(&name);
        let data = if in_deck {
            if std::fs::metadata(gostd::os::path(v)).is_ok() {
                bail!("{} names both a part of the deck and a local file", q(v));
            }
            self.pkg.part(&name)?.bytes()?
        } else {
            read_image_file(v, opc::default_limits().max_part_size as u64).map_err(
                |err| errorf!(wrap err; "not a part of the deck, and not a readable file: {err}"),
            )?
        };
        let f = pptx_derive::sniff_image(&data);
        if format == "svg" && f != "svg" {
            bail!("{v} is not an SVG document");
        }
        if format == "raster" && f == "svg" {
            bail!("{v} is an SVG: give it as svg, with a PNG, JPEG or GIF fallback as image");
        }
        if format == "raster" && !["png", "jpeg", "gif"].contains(&f.as_str()) {
            bail!("{v} is not a PNG, JPEG or GIF image");
        }
        if f != "svg" {
            let m = pptx_derive::read_media(&data);
            if !m.has_px {
                bail!("{v}: {}", m.px_reason);
            }
        }
        if in_deck {
            return Ok(self.pkg.part(&name)?.name());
        }
        self.store_media(&data, &f)
    }

    /// storeMedia returns a media part holding data: an existing part under
    /// /ppt/media/ with the same bytes and the format's content type, else a
    /// new part /ppt/media/imageN.ext (N one more than the largest in use,
    /// nextMedia), with the content type Default for its extension added when the deck
    /// has none.
    pub(crate) fn store_media(&self, data: &[u8], format: &str) -> Result<String> {
        let (ext, content_type) = pptx_derive::MEDIA_FORMATS
            .get(format)
            .copied()
            .unwrap_or_default();
        self.media_index()?;
        let sum = gostd::hash::sha256(data);
        let same = self
            .media
            .borrow()
            .as_ref()
            .and_then(|idx| idx.get(&sum).cloned());
        if let Some(p) = same
            && let Ok(pt) = self.pkg.part(&p)
            && pt.content_type().is_ok_and(|ct| ct == content_type)
        {
            return Ok(p);
        }
        // The largest N of an imageN part, or of an imageN that a relationship
        // targets although the part is missing (a dangling relationship must
        // not come to point at the new part).
        let targets = self.rel_targets()?;
        let names = self.pkg.names();
        let n = next_media(names.iter().chain(&targets));
        let name = format!("/ppt/media/image{}.{ext}", itoa(n));
        let ct = self.pkg.content_types()?;
        self.ws.declare_part(opc::CONTENT_TYPES_NAME);
        if ct.default(ext).is_none() {
            ct.set_default(ext, content_type)?;
            self.added_defaults
                .borrow_mut()
                .insert(gostd::strings::to_lower(ext), true);
        }
        self.pkg.add_part(&name, data, content_type)?;
        self.ws.declare_part(&name);
        self.media
            .borrow_mut()
            .get_or_insert_default()
            .insert(sum, name.clone());
        Ok(name)
    }
}

/// nextMedia returns the N of the next /ppt/media/imageN.ext beside the
/// parts names: one more than the largest in use, or the first free one
/// when the largest is the last an int holds.
fn next_media<'a>(names: impl Iterator<Item = &'a String>) -> i64 {
    let used: HashSet<i64> = names.filter_map(|name| media_number(name)).collect();
    let highest = used.iter().copied().fold(0, i64::max);
    highest.checked_add(1).unwrap_or_else(|| {
        let free = (1..i64::MAX).find(|n| !used.contains(n));
        free.unwrap_or(i64::MAX) // some n is free: names are fewer than ints
    })
}

/// media_number returns the N of a media part's name, /ppt/media/imageN.ext
/// in any letter case; None for another name or an N past an int.
fn media_number(name: &str) -> Option<i64> {
    const PREFIX: &str = "/ppt/media/image";
    let rest = name
        .get(PREFIX.len()..)
        .filter(|_| name[..PREFIX.len()].eq_ignore_ascii_case(PREFIX))?;
    let (n, ext) = rest.split_once('.')?;
    if ext.is_empty() || ext.contains('/') || n.is_empty() || !n.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    gostd::strconv::atoi(n).ok()
}

impl Tx {
    /// mediaIndex maps the SHA-256 of each part under /ppt/media/ to the part,
    /// listed once per transaction (the first part in zip order for equal
    /// bytes), in self.media.
    pub(crate) fn media_index(&self) -> Result<()> {
        if self.media.borrow().is_some() {
            return Ok(());
        }
        let mut idx = BTreeMap::new();
        for name in self.pkg.names() {
            if !gostd::strings::to_lower(&name).starts_with("/ppt/media/") {
                continue;
            }
            idx.entry(self.pkg.part(&name)?.digest()?.0).or_insert(name);
        }
        *self.media.borrow_mut() = Some(idx);
        Ok(())
    }

    /// release removes, for each relationship id the picture embedded before
    /// the write, the slide's relationship when no attribute in the slide
    /// refers to the id any more, and then its target part when no
    /// relationship in the package targets it. Nothing else is removed: a part
    /// another slide, layout or picture uses stays.
    pub(crate) fn release(&self, slide: &str, rids: &[String]) -> Result<()> {
        if rids.is_empty() {
            return Ok(());
        }
        let doc = self.pkg.part(slide)?.tree()?;
        let mut used = HashSet::new();
        if let Some(root) = doc.root() {
            root.walk(&mut |n| {
                if n.kind() == Kind::ElementNode {
                    used.extend(n.attrs().into_iter().map(|a| a.value));
                }
                true
            });
        }
        let rels = self.pkg.rels(slide)?;
        for rid in rids {
            if used.contains(rid.as_str()) {
                continue;
            }
            let Some(r) = rels.get(rid) else {
                continue;
            };
            self.ws.declare_part(&rels.name());
            rels.remove(rid);
            if r.external() {
                continue;
            }
            let Some(target) = rels.target_part(&r).ok().filter(|p| self.pkg.has(p)) else {
                continue;
            };
            if !matches!(self.referenced(&target), Ok(false)) {
                continue;
            }
            self.drop_part(&target)?;
        }
        Ok(())
    }

    /// dropPart deletes a part nothing refers to any more (released media, a
    /// deleted slide's parts) with its content-type Override, declaring both,
    /// forgets it as indexed media, and removes a content-type Default this
    /// plan added for its extension when no part with it is left
    /// (dropAddedDefault). Its relationships part, if any, is the caller's.
    pub(crate) fn drop_part(&self, name: &str) -> Result<()> {
        self.ws.declare_part(name);
        self.ws.declare_part(opc::CONTENT_TYPES_NAME);
        self.pkg.delete_part(name)?;
        self.retired
            .borrow_mut()
            .insert(opc::part_key(name), name.to_string());
        if let Some(media) = self.media.borrow_mut().as_mut() {
            media.retain(|_, p| p != name);
        }
        self.drop_added_default(name)
    }

    /// relTargets lists the part names every internal relationship of the
    /// package targets.
    pub(crate) fn rel_targets(&self) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for name in self.pkg.names() {
            let Some(src) = rels_source(&name) else {
                continue;
            };
            let rels = self.pkg.rels(&src)?;
            out.extend(
                rels.all()
                    .iter()
                    .filter(|r| !r.external())
                    .filter_map(|r| rels.target_part(r).ok()),
            );
        }
        Ok(out)
    }

    /// referenced reports whether any internal relationship of any part of
    /// the package targets part.
    pub(crate) fn referenced(&self, part: &str) -> Result<bool> {
        for name in self.pkg.names() {
            let Some(src) = rels_source(&name) else {
                continue;
            };
            let rels = self.pkg.rels(&src)?;
            let to_part = |r: &opc::Relationship| {
                !r.external()
                    && rels
                        .target_part(r)
                        .is_ok_and(|tp| gostd::strings::equal_fold(&tp, part))
            };
            if rels.all().iter().any(to_part) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// dropAddedDefault removes the content-type Default for a deleted media
    /// part's extension when this plan added that Default and no part with
    /// the extension is left, so that adding and removing media in one plan
    /// leaves the content types as they were. A Default the deck had before
    /// the plan is never removed: it is the deck's, whatever it serves.
    pub(crate) fn drop_added_default(&self, deleted: &str) -> Result<()> {
        let ext_of = |name: &str| {
            let ext = gostd::path::ext(name);
            ext.strip_prefix('.').unwrap_or(ext).to_string()
        };
        let ext = gostd::strings::to_lower(&ext_of(deleted));
        if ext.is_empty() || !self.added_defaults.borrow().contains_key(&ext) {
            return Ok(());
        }
        if self
            .pkg
            .names()
            .iter()
            .any(|n| gostd::strings::equal_fold(&ext_of(n), &ext))
        {
            return Ok(());
        }
        let ct = self.pkg.content_types()?;
        self.ws.declare_part(opc::CONTENT_TYPES_NAME);
        ct.remove_default(&ext);
        self.added_defaults.borrow_mut().remove(&ext);
        Ok(())
    }
}

/// relsSource returns the source part of a relationships part
/// (/ppt/slides/_rels/slide1.xml.rels is /ppt/slides/slide1.xml; the
/// package's /_rels/.rels is "/").
pub(crate) fn rels_source(name: &str) -> Option<String> {
    let (dir, file) = gostd::path::split(name);
    let (dir, file) = (
        dir.strip_suffix("_rels/").filter(|d| d.ends_with('/'))?,
        file.strip_suffix(".rels")?,
    );
    Some(format!("{dir}{file}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relates_part_names() {
        for (slide, part, want) in [
            (
                "/ppt/slides/slide1.xml",
                "/ppt/media/image3.png",
                "../media/image3.png",
            ),
            ("/ppt/slides/slide1.xml", "/ppt/slides/x.png", "x.png"),
            ("/slide.xml", "/ppt/media/a.png", "ppt/media/a.png"),
        ] {
            assert_eq!(rel_target(slide, part), want);
        }
        assert_eq!(
            rels_source("/ppt/slides/_rels/slide1.xml.rels").as_deref(),
            Some("/ppt/slides/slide1.xml")
        );
        assert_eq!(rels_source("/_rels/.rels").as_deref(), Some("/"));
        assert_eq!(rels_source("/ppt/slides/slide1.xml"), None);
    }

    #[test]
    fn numbers_media_parts() {
        for (name, want) in [
            ("/ppt/media/image12.png", Some(12)),
            ("/PPT/Media/IMAGE007.a.b", Some(7)),
            ("/ppt/media/image.png", None),
            ("/ppt/media/image1.", None),
            ("/ppt/media/image1", None),
            ("/ppt/media/image1.x/y", None),
            ("/ppt/media/image1a.png", None),
            ("/ppt/media/image9223372036854775808.png", None),
            ("/ppt/media/imagé1.png", None),
            ("/é", None),
        ] {
            assert_eq!(media_number(name), want, "{name}");
        }
    }

    #[test]
    fn takes_the_next_media_number() {
        for (used, want) in [
            (&[][..], 1),
            (&["1", "7", "3"], 8),
            (&["9223372036854775806"], i64::MAX),
            (&["9223372036854775807"], 1),
            (&["1", "02", "9223372036854775807", "4"], 3),
            (&["9223372036854775808"], 1),
        ] {
            let names: Vec<_> = used
                .iter()
                .map(|n| format!("/ppt/media/image{n}.png"))
                .collect();
            assert_eq!(next_media(names.iter()), want, "{used:?}");
        }
    }

    #[test]
    fn words_file_faults_as_go() {
        let msg = |p: &str| gostd::os::read_file(p).map(|_| ()).unwrap_err().to_string();
        assert_eq!(
            msg("no/such.png"),
            "open no/such.png: no such file or directory"
        );
        assert_eq!(msg("a\0b"), "open a\0b: invalid argument");
    }
}
