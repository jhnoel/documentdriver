use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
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
pub static RECT_SIDES: [&'static str; 4] = ["l", "t", "r", "b"];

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

// PORT: the Go variable percentRe (picture.go:55); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn percent_re() -> Rc<()> {
    todo!()
}

/// ParsePercent reads an a:ST_Percentage value: an integer in 1000ths of a
/// percent, or the strict form "33.333%". A strict value finer than
/// 0.001% is an error rather than rounded.
pub fn parse_percent(s: &str) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

/// readRelRect reads a CT_RelativeRect; absent attributes are 0, the
/// schema default.
pub(crate) fn read_rel_rect(n: Node) -> std::result::Result<[i64; 4], gostd::Error> {
    todo!()
}

/// ReadPicFill reads a p:blipFill: its a:srcRect, its fill mode and the
/// stretch's a:fillRect.
pub fn read_pic_fill(blip_fill: impl Into<Option<Node>>) -> std::result::Result<PicFill, gostd::Error> {
    todo!()
}

/// ReadPicLocks reads a:picLocks under a p:cNvPicPr: every attribute
/// without a prefix as an xsd:boolean flag, by name. No a:picLocks is no
/// flags; an unreadable flag is an error, never false.
pub fn read_pic_locks(c_nv_pic_pr: impl Into<Option<Node>>) -> std::result::Result<std::collections::BTreeMap<String, bool>, gostd::Error> {
    todo!()
}

/// TrueLocks lists the flags that are set, sorted by name.
pub fn true_locks(m: &std::collections::BTreeMap<String, bool>) -> Vec<String> {
    todo!()
}

/// SVGBlip returns the asvg:svgBlip of a blip's SVG extension, or nil.
pub fn svg_blip(blip: impl Into<Option<Node>>) -> Option<Node> {
    todo!()
}

/// BlipExt returns the a:ext with the given uri in a blip's a:extLst, or
/// nil.
pub fn blip_ext(blip: impl Into<Option<Node>>, uri: &str) -> Option<Node> {
    todo!()
}

/// MediaFormats describes the formats of picture images, keyed by the format named by the bytes: the
/// extension PowerPoint gives such media parts and the content type it
/// registers for that extension. Extensions and types are those of the
/// PowerPoint-native corpus decks ($PPTX_CORPUS/manifest.jsonl, 1024
/// decks): Default png image/png (180 decks), jpeg image/jpeg (948), gif
/// image/gif (16), svg image/svg+xml (12).
pub static MEDIA_FORMATS: LazyLock<std::collections::BTreeMap<&'static str, (&'static str, &'static str,)>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("gif", ("gif", "image/gif",)),
    ("jpeg", ("jpeg", "image/jpeg",)),
    ("png", ("png", "image/png",)),
    ("svg", ("svg", "image/svg+xml",)),
]));

/// SniffImage names the format of image bytes from their signature: png,
/// jpeg, gif, or svg for a well-formed XML document whose root is an SVG
/// svg element. Anything else is "".
pub fn sniff_image(b: &[u8]) -> String {
    todo!()
}

/// Media is what the bytes of a media part say: their SHA-256 and, for
/// PNG, JPEG and GIF, the pixel size read from the header by the standard
/// library's decoders.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Media {
    pub sha256: String,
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
    todo!()
}
