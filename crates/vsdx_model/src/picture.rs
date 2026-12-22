use crate::*;
use gostd::hash::Sha256;
use gostd::math::to_int;
use ooxml_tree::Node;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use vsdx_doc::Document;
use vsdx_inherit::{Resolver, Shape};

/// PictureInfo is a picture's image facts (docs/contract.md §8): the media
/// part, its content type, size, SHA-256 and pixel size (HasPx), and
/// the crop [l, t, r, b] in percent (HasCrop).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PictureInfo {
    pub image: String,
    pub type_: String,
    pub bytes: i64,
    pub sha256: String,
    pub px: [i64; 2],
    pub has_px: bool,
    pub crop: Cell<[f64; 4]>,
    pub has_crop: Cell<bool>,
}

/// mediaFacts is the cached facts of one media part.
#[derive(Default)]
pub(crate) struct MediaFacts {
    pub(crate) typ: String,
    pub(crate) bytes: i64,
    pub(crate) sha: String,
    pub(crate) px: Option<[i64; 2]>,
}

/// RelID returns the r:id of a ForeignData element's Rel child.
pub fn rel_id(foreign: impl Into<Option<Node>>) -> String {
    let Some(foreign) = foreign.into() else {
        return String::new();
    };
    foreign
        .elements_seq()
        .filter(|c| c.local() == vsdx_vsd::ELEM_REL)
        .flat_map(|c| c.attrs_seq())
        .find(|(name, _)| *name == "id" || name.ends_with(":id"))
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default()
}

/// pictureOf fills o.Picture from the ForeignData of a picture shape
/// stored in part: the relationship's target media part and its facts
/// (cached per part in cache), and the crop from the Img cells. A
/// missing relationship or part is a note on the page.
#[allow(clippy::too_many_arguments)]
pub(crate) fn picture_of(
    o: &Object,
    p: &Page,
    d: &Document,
    r: &Resolver,
    s: &Shape,
    part: &str,
    foreign: Option<Node>,
    cache: &mut HashMap<String, Rc<MediaFacts>>,
) {
    let id = rel_id(foreign);
    let target = d
        .pkg
        .as_ref()
        .filter(|_| !id.is_empty() && !part.is_empty())
        .and_then(|pkg| {
            let rels = pkg.rels(part).ok()?;
            let rel = rels.get(&id).filter(|rel| !rel.external())?;
            let target = rels.target_part(&rel).ok()?;
            (!target.is_empty() && pkg.has(&target)).then_some((pkg, target))
        });
    let Some((pkg, target)) = target else {
        note(p, &o.id, "picture image relationship or part is missing");
        return;
    };
    let f = cache
        .entry(target.clone())
        .or_insert_with(|| Rc::new(read_media(pkg, &target)))
        .clone();
    let pic = PictureInfo {
        image: target,
        type_: f.typ.clone(),
        bytes: f.bytes,
        sha256: f.sha.clone(),
        px: f.px.unwrap_or_default(),
        has_px: f.px.is_some(),
        ..PictureInfo::default()
    };
    if f.px.is_none() {
        omit(
            o,
            "media.px",
            format!("pixel size not derived for {}", f.typ),
        );
    }
    crop_of(o, &pic, r, s);
    o.picture.replace(Some(Rc::new(pic)));
}

/// readMedia reads one media part's content type, size, hash and, for
/// PNG and JPEG, its header's pixel size.
pub(crate) fn read_media(pkg: &Rc<opc::Package>, name: &str) -> MediaFacts {
    let mut f = MediaFacts::default();
    let Ok(pt) = pkg.part(name) else {
        return f;
    };
    f.typ = pt.content_type().unwrap_or_default();
    let mut w = MediaWriter {
        hash: Sha256::new(),
        head: HeadWriter {
            max: HEADER_PREFIX,
            ..HeadWriter::default()
        },
    };
    let Ok(n) = pt.write_to(&mut w) else {
        return f;
    };
    f.bytes = n;
    f.sha = gostd::hex::encode_to_string(&w.hash.sum());
    f.px = header_px(&f.typ, &w.head.b);
    f
}

/// MediaWriter hashes what is written to it and keeps its first bytes.
struct MediaWriter {
    hash: Sha256,
    head: HeadWriter,
}

impl std::io::Write for MediaWriter {
    /// write takes all of b.
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.hash.write(b);
        self.head.keep(b);
        Ok(b.len())
    }

    /// flush does nothing.
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// HeaderPrefix is how much of a media part is kept for the header
/// decode: a PNG IHDR is in the first bytes and a JPEG SOF within it in
/// practice; a part is hashed whole but never held.
pub const HEADER_PREFIX: i64 = 262144;

/// HeadWriter keeps the first Max bytes written to it in B.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeadWriter {
    pub b: Vec<u8>,
    pub max: i64,
}

impl HeadWriter {
    /// Write keeps what fits under Max and reports all bytes written.
    pub fn write(&mut self, b: &[u8]) -> Result<i64, gostd::Error> {
        self.keep(b);
        Ok(b.len() as i64)
    }

    /// keep keeps what of b fits under max.
    fn keep(&mut self, b: &[u8]) {
        let room = usize::try_from(self.max)
            .unwrap_or(0)
            .saturating_sub(self.b.len());
        self.b.extend_from_slice(&b[..room.min(b.len())]);
    }
}

/// HeaderPx returns the pixel size a PNG or JPEG header in head
/// declares, and false for any other type or a header that does not
/// decode.
pub fn header_px(typ: &str, head: &[u8]) -> Option<[i64; 2]> {
    if typ != ooxml_ctypes::CT_IMAGE_PNG && typ != ooxml_ctypes::CT_IMAGE_JPEG {
        return None;
    }
    let (cfg, _) = gostd::image::decode_config(head).ok()?;
    Some([cfg.width, cfg.height])
}

/// cropOf derives a picture's crop from ImgOffsetX/Y and ImgWidth/Height
/// when they are in the forms §3 writes (ImgWidth Width*a, ImgOffsetX
/// ImgWidth*b, likewise for the height): l = -100b, r = 100 - 100/a - l;
/// b and t likewise. No Img cells shows no crop; other forms omit crop.
pub(crate) fn crop_of(o: &Object, pic: &PictureInfo, r: &Resolver, s: &Shape) {
    let get = |name| {
        r.cell(Some(s), &vsdx_sheet::shape_cell(name))
            .map(|(c, _)| c.f)
    };
    let cells = [
        get("ImgWidth"),
        get("ImgHeight"),
        get("ImgOffsetX"),
        get("ImgOffsetY"),
    ];
    if cells.iter().all(Option::is_none) {
        return;
    }
    let [wf, hf, xf, yf] = cells.map(Option::unwrap_or_default);
    let form = (
        factor(&wf, "Width"),
        factor(&hf, "Height"),
        factor(&xf, "ImgWidth"),
        factor(&yf, "ImgHeight"),
    );
    let (Some(a), Some(c), Some(bx), Some(by)) = form else {
        omit(o, "crop", "Img cells not in the crop form");
        return;
    };
    if a <= 0.0 || c <= 0.0 {
        omit(o, "crop", "Img cells not in the crop form");
        return;
    }
    let (l, bottom) = (-bx * 100.0, -by * 100.0);
    let (right, top) = (100.0 - 100.0 / a - l, 100.0 - 100.0 / c - bottom);
    let crop = [round2(l), round2(top), round2(right), round2(bottom)];
    if crop == [0.0; 4] {
        return;
    }
    pic.crop.set(crop);
    pic.has_crop.set(true);
}

/// factor parses "Name*k" (spaces allowed) and returns k.
pub(crate) fn factor(f: &str, name: &str) -> Option<f64> {
    let f = f.replace(' ', "");
    let rest = f.strip_prefix(name)?.strip_prefix('*')?;
    let rest = rest.strip_prefix('(').unwrap_or(rest);
    vsdx_vsd::number(rest.strip_suffix(')').unwrap_or(rest))
}

/// round2 rounds to two decimals, as read's percentages show.
pub(crate) fn round2(v: f64) -> f64 {
    if v < 0.0 && v > -0.005 {
        return 0.0;
    }
    let n = v * 100.0;
    let n = if n < 0.0 { n - 0.5 } else { n + 0.5 };
    to_int(n) as f64 / 100.0
}
