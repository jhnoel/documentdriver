use crate::*;
use gostd::errorf;
use gostd::fmt::q;
use gostd::strconv;
use ooxml_tree::Node;
use std::sync::LazyLock;

/// SVGBlipExt is the extension URI under which PowerPoint stores the SVG
/// of a picture (asvg:svgBlip) inside the main a:blip, whose own r:embed is
/// the raster fallback. Taken from PowerPoint 16 decks in the corpus
/// (ShapeCrawler's 059_crop-images.pptx).
pub const SVG_BLIP_EXT: &str = "{96DAC541-7B7A-43D3-8B79-37D633B846F1}";

/// SVGNS is the namespace of asvg:svgBlip.
pub const SVGNS: &str = "http://schemas.microsoft.com/office/drawing/2016/SVG/main";

/// RectSides are the attributes of a:srcRect and a:fillRect
/// (CT_RelativeRect) in the order the views show them.
pub static RECT_SIDES: [&str; 4] = ["l", "t", "r", "b"];

/// PicFill is a picture's blip fill as stored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PicFill {
    /// Crop is a:srcRect's l, t, r, b in 1000ths of a percent of the
    /// image (ST_Percentage; absent attributes are 0, the schema default),
    /// nil when there is no a:srcRect.
    pub crop: Option<[i64; 4]>,
    /// Fit is the fill mode: "stretch" or "tile", "" when the blip fill
    /// holds neither.
    pub fit: String,
    /// FillRect is a:stretch/a:fillRect's l, t, r, b in 1000ths of a
    /// percent of the box, nil when the stretch has no a:fillRect.
    pub fill_rect: Option<[i64; 4]>,
}

/// Reports whether s has the strict form of a percentage,
/// `-?[0-9]+(\.[0-9]+)?%`.
///
/// (Go: `percentRe`)
fn is_strict_percent(s: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let Some(s) = s.strip_suffix('%') else {
        return false;
    };
    let s = s.strip_prefix('-').unwrap_or(s);
    match s.split_once('.') {
        None => digits(s),
        Some((whole, frac)) => digits(whole) && digits(frac),
    }
}

/// ParsePercent reads an a:ST_Percentage value: an integer in 1000ths of a
/// percent, or the strict form "33.333%". A strict value finer than
/// 0.001% is an error rather than rounded.
pub fn parse_percent(s: &str) -> std::result::Result<i64, gostd::Error> {
    if let Ok(v) = strconv::parse_int(s, 10, 32) {
        return Ok(v);
    }
    if is_strict_percent(s)
        && let Ok(f) = strconv::parse_float(&s[..s.len() - 1], 64)
    {
        let v = (f * 1000.0).round();
        if (v - f * 1000.0).abs() < 1e-6 && v.abs() <= i32::MAX as f64 {
            return Ok(v as i64);
        }
    }
    Err(errorf!(
        "{} is not an ST_Percentage (1000ths of a percent)",
        q(s)
    ))
}

/// readRelRect reads a CT_RelativeRect; absent attributes are 0, the
/// schema default.
pub(crate) fn read_rel_rect(n: Node) -> std::result::Result<[i64; 4], gostd::Error> {
    let mut r = [0; 4];
    for (v, a) in r.iter_mut().zip(RECT_SIDES) {
        if let Some(s) = n.attr(a) {
            *v = parse_percent(&s).map_err(|err| AttrError::new(n.name(), a, &s, err))?;
        }
    }
    Ok(r)
}

/// ReadPicFill reads a p:blipFill: its a:srcRect, its fill mode and the
/// stretch's a:fillRect.
pub fn read_pic_fill(
    blip_fill: impl Into<Option<Node>>,
) -> std::result::Result<PicFill, gostd::Error> {
    let mut f = PicFill::default();
    let Some(blip_fill) = blip_fill.into() else {
        return Err(errorf!("no p:blipFill"));
    };
    f.crop = child(blip_fill, DML, "srcRect")
        .map(read_rel_rect)
        .transpose()?;
    if let Some(stretch) = child(blip_fill, DML, "stretch") {
        f.fit = "stretch".into();
        f.fill_rect = child(stretch, DML, "fillRect")
            .map(read_rel_rect)
            .transpose()?;
    } else if child(blip_fill, DML, "tile").is_some() {
        f.fit = "tile".into();
    }
    Ok(f)
}

/// ReadPicLocks reads a:picLocks under a p:cNvPicPr: every attribute
/// without a prefix as an xsd:boolean flag, by name. No a:picLocks is no
/// flags; an unreadable flag is an error, never false.
pub fn read_pic_locks(
    c_nv_pic_pr: impl Into<Option<Node>>,
) -> std::result::Result<std::collections::BTreeMap<String, bool>, gostd::Error> {
    let mut out = std::collections::BTreeMap::new();
    let Some(pl) = child(c_nv_pic_pr, DML, "picLocks") else {
        return Ok(out);
    };
    for a in pl.attrs() {
        if a.name.contains(':') || a.name == "xmlns" {
            continue;
        }
        let v = attr_bool(pl, a.name)?;
        out.insert(a.name.to_string(), v);
    }
    Ok(out)
}

/// TrueLocks lists the flags that are set, sorted by name.
pub fn true_locks(m: &std::collections::BTreeMap<String, bool>) -> Vec<String> {
    m.iter()
        .filter(|(_, v)| **v)
        .map(|(k, _)| k.clone())
        .collect()
}

/// SVGBlip returns the asvg:svgBlip of a blip's SVG extension, or nil.
pub fn svg_blip(blip: impl Into<Option<Node>>) -> Option<Node> {
    blip_ext(blip, SVG_BLIP_EXT)?
        .elements_seq()
        .find(|c| c.space() == SVGNS && c.local() == "svgBlip")
}

/// BlipExt returns the a:ext with the given uri in a blip's a:extLst, or
/// nil.
pub fn blip_ext(blip: impl Into<Option<Node>>, uri: &str) -> Option<Node> {
    child(blip, DML, "extLst")?
        .elements_seq()
        .find(|&e| is(e, DML, "ext") && attr_or_empty(e, "uri") == uri)
}

/// MediaFormats describes the formats of picture images, keyed by the format named by the bytes: the
/// extension PowerPoint gives such media parts and the content type it
/// registers for that extension. Extensions and types are those of the
/// PowerPoint-native corpus decks ($PPTX_CORPUS/manifest.jsonl, 1024
/// decks): Default png image/png (180 decks), jpeg image/jpeg (948), gif
/// image/gif (16), svg image/svg+xml (12).
pub static MEDIA_FORMATS: LazyLock<
    std::collections::BTreeMap<&'static str, (&'static str, &'static str)>,
> = LazyLock::new(|| {
    std::collections::BTreeMap::from([
        ("gif", ("gif", ooxml_ctypes::CT_IMAGE_GIF)),
        ("jpeg", ("jpeg", ooxml_ctypes::CT_IMAGE_JPEG)),
        ("png", ("png", ooxml_ctypes::CT_IMAGE_PNG)),
        ("svg", ("svg", ooxml_ctypes::CT_IMAGE_SVG_XML)),
    ])
});

/// SniffImage names the format of image bytes from their signature: png,
/// jpeg, gif, or svg for a well-formed XML document whose root is an SVG
/// svg element. Anything else is "".
pub fn sniff_image(b: &[u8]) -> String {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return "png".into();
    }
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return "jpeg".into();
    }
    if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        return "gif".into();
    }
    match ooxml_tree::parse(b).ok().and_then(|doc| doc.root()) {
        Some(r) if r.local() == "svg" && r.space() == "http://www.w3.org/2000/svg" => "svg".into(),
        _ => String::new(),
    }
}

/// Media is what the bytes of a media part say: their format and, for
/// PNG, JPEG and GIF, the pixel size read from the header by the standard
/// library's decoders.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Media {
    /// SniffImage's name, "" when not recognised
    pub format: String,
    /// W and H are the pixel size; HasPx is false when it is not derived
    /// (SVG, other formats, or a header the decoder cannot read), with
    /// the reason in PxReason.
    pub w: i64,
    pub h: i64,
    pub has_px: bool,
    pub px_reason: String,
}

/// ReadMedia derives the facts of media bytes.
pub fn read_media(b: &[u8]) -> Media {
    let mut m = Media {
        format: sniff_image(b),
        ..Default::default()
    };
    match m.format.as_str() {
        "png" | "jpeg" | "gif" => match gostd::image::decode_config(b) {
            Ok((cfg, _)) => (m.w, m.h, m.has_px) = (cfg.width, cfg.height, true),
            Err(err) => m.px_reason = format!("the {} header does not decode: {err}", m.format),
        },
        "svg" => m.px_reason = "an SVG has no pixel size".into(),
        _ => m.px_reason = "not a PNG, JPEG or GIF image".into(),
    }
    m
}
