use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// The DrawingML namespaces of an inline picture (transitional, as the
/// template is).
pub(crate) const NS_WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";

pub(crate) const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

pub(crate) const NS_PIC: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";

/// emuPerPx is the EMU of one CSS pixel (read's emuToPx).
pub(crate) const EMU_PER_PX: i64 = 9525;

/// maxImagePx bounds a picture's width and height in pixels (about 26
/// metres at 96 per inch; Word's own limit is far smaller).
pub(crate) const MAX_IMAGE_PX: i64 = 100000;

/// Image is a picture decoded from a data: URL.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Image {
    /// ContentType and Ext name the media part's type and extension.
    pub content_type: String,
    pub ext: String,
    /// Data are the image's bytes.
    pub data: Vec<u8>,
    /// Width and Height are its own size in pixels.
    pub width: i64,
    pub height: i64,
}

/// imageFormats are the formats a data: URL may carry: its media type, the
/// part's extension and content type, and the header decoder.
// PORT: the Go variable imageFormats (images.go:51); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn image_formats() -> std::collections::BTreeMap<String, (String, String, Rc<dyn Fn(&[u8]) -> std::result::Result<gostd::image::Config, gostd::Error>>,)> {
    todo!()
}

/// DecodeImage reads a data: URL (data:<mime>;base64,<payload>) of a PNG,
/// JPEG or GIF; anything else, or bytes that are not that format, is
/// refused as content (an ElementError for img).
pub fn decode_image(src: &str) -> std::result::Result<Image, gostd::Error> {
    todo!()
}

/// Picture is what Options.Image gives a placed image: the relationship id
/// of its media part from the part being built, a drawing object id unique
/// in the document, and its own size in pixels.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Picture {
    pub rid: String,
    pub id: i64,
    pub width: i64,
    pub height: i64,
}

/// imgErr refuses an image.
pub(crate) fn img_err(msg: impl Into<String>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// extent is the picture's size in EMU: the HTML's width and height, one
/// of them scaled from the image's aspect, or its own size.
pub(crate) fn extent(a: &docx_html::Atom, p: &Picture) -> std::result::Result<(i64, i64), gostd::Error> {
    todo!()
}

/// drawing is the w:drawing of an inline picture.
pub(crate) fn drawing(a: &docx_html::Atom, p: &Picture, cx: i64, cy: i64) -> String {
    todo!()
}
