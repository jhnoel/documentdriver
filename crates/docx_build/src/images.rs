// Images (create): an <img> whose src is a data: URL of a PNG, JPEG or
// GIF becomes an inline DrawingML picture, as Word writes one: its bytes
// a media part the caller adds (Options.Image), its size the HTML's width
// and height in CSS pixels (read's unit: 9525 EMU), or the image's own
// at 96 pixels per inch, scaled to keep its aspect when only one is given.
use crate::*;
use gostd::image::{Config, gif, jpeg, png};
use ooxml_ctypes::{CT_IMAGE_GIF, CT_IMAGE_JPEG, CT_IMAGE_PNG};

/// The DrawingML namespaces of an inline picture (transitional, as the
/// template is).
pub(crate) const NS_WP: &str =
    "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";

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

/// ImageFormat is one format a data: URL may carry: the part's extension
/// and content type, and the header decoder.
pub(crate) struct ImageFormat {
    pub(crate) ext: &'static str,
    pub(crate) ct: &'static str,
    pub(crate) config: fn(&[u8]) -> std::result::Result<Config, gostd::Error>,
}

/// imageFormats are the formats a data: URL may carry, by media type.
pub(crate) fn image_format(mime: &str) -> Option<ImageFormat> {
    Some(match mime {
        CT_IMAGE_PNG => ImageFormat {
            ext: "png",
            ct: CT_IMAGE_PNG,
            config: png::decode_config,
        },
        CT_IMAGE_JPEG => ImageFormat {
            ext: "jpeg",
            ct: CT_IMAGE_JPEG,
            config: jpeg::decode_config,
        },
        CT_IMAGE_GIF => ImageFormat {
            ext: "gif",
            ct: CT_IMAGE_GIF,
            config: gif::decode_config,
        },
        _ => return None,
    })
}

/// DecodeImage reads a data: URL (data:<mime>;base64,<payload>) of a PNG,
/// JPEG or GIF; anything else, or bytes that are not that format, is
/// refused as content (an ElementError for img).
pub fn decode_image(src: &str) -> std::result::Result<Image, gostd::Error> {
    let parts = src
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(','))
        .and_then(|(meta, payload)| Some((meta.split_once(';')?, payload)));
    let Some(((mime, "base64"), payload)) = parts else {
        return Err(img_err(
            "an image's src is a data: URL, data:<mime>;base64,<bytes>",
        ));
    };
    let Some(f) = image_format(&gostd::strings::to_lower(mime)) else {
        return Err(img_err(format!(
            "an image is PNG, JPEG or GIF (data:image/png, image/jpeg or image/gif); got {}",
            gostd::fmt::q(mime)
        )));
    };
    let data = gostd::base64::STD_ENCODING
        .decode_string(payload)
        .map_err(|err| img_err(format!("an image's data: URL is not valid base64: {err}")))?;
    let cfg = (f.config)(&data)
        .map_err(|err| img_err(format!("an image's bytes are not a {mime} image: {err}")))?;
    if cfg.width < 1 || cfg.height < 1 || cfg.width > MAX_IMAGE_PX || cfg.height > MAX_IMAGE_PX {
        return Err(img_err(format!(
            "an image is 1 to {MAX_IMAGE_PX} pixels wide and high"
        )));
    }
    Ok(Image {
        content_type: f.ct.into(),
        ext: f.ext.into(),
        data,
        width: cfg.width,
        height: cfg.height,
    })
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
pub(crate) fn img_err(msg: impl Into<String>) -> gostd::Error {
    element_err("img", msg)
}

/// extent is the picture's size in EMU: the HTML's width and height, one
/// of them scaled from the image's aspect, or its own size.
pub(crate) fn extent(
    a: &docx_html::Atom,
    p: &Picture,
) -> std::result::Result<(i64, i64), gostd::Error> {
    let o = object_of(a);
    let (mut w, mut h) = (p.width, p.height);
    let (aw, ah) = (i64::from(o.width.v), i64::from(o.height.v));
    match (o.width.ok, o.height.ok) {
        (true, true) => (w, h) = (aw, ah),
        (true, false) => (w, h) = (aw, 1.max((aw * h + w / 2) / w)),
        (false, true) => (w, h) = (1.max((ah * w + h / 2) / h), ah),
        (false, false) => {}
    }
    if w < 1 || h < 1 || w > MAX_IMAGE_PX || h > MAX_IMAGE_PX {
        return Err(img_err(format!(
            "an image's width and height are 1 to {MAX_IMAGE_PX} pixels"
        )));
    }
    Ok((w * EMU_PER_PX, h * EMU_PER_PX))
}

/// drawing is the w:drawing of an inline picture.
pub(crate) fn drawing(a: &docx_html::Atom, p: &Picture, cx: i64, cy: i64) -> String {
    let id = p.id;
    let o = object_of(a);
    let descr = if o.alt.ok && !o.alt.v.is_empty() {
        format!(r#" descr="{}""#, docx_html::escape_attr(&o.alt.v))
    } else {
        String::new()
    };
    let rid = &p.rid;
    [
        format!(r#"<w:drawing><wp:inline xmlns:wp="{NS_WP}" distT="0" distB="0" distL="0" distR="0">"#),
        format!(r#"<wp:extent cx="{cx}" cy="{cy}"/><wp:effectExtent l="0" t="0" r="0" b="0"/>"#),
        format!(r#"<wp:docPr id="{id}" name="Picture {id}"{descr}/>"#),
        format!(r#"<wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a="{NS_A}" noChangeAspect="1"/></wp:cNvGraphicFramePr>"#),
        format!(r#"<a:graphic xmlns:a="{NS_A}"><a:graphicData uri="{NS_PIC}">"#),
        format!(r#"<pic:pic xmlns:pic="{NS_PIC}"><pic:nvPicPr><pic:cNvPr id="{id}" name="Picture {id}"{descr}/><pic:cNvPicPr/></pic:nvPicPr>"#),
        format!(r#"<pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#),
        format!(r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#),
        "</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing>".to_string(),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use docx_html::{Atom, AtomObject, Opt};
    use std::rc::Rc;

    /// An image atom of the given size, 0 for one not written.
    fn sized(w: u32, h: u32) -> Atom {
        let object = AtomObject {
            width: Opt { v: w, ok: w != 0 },
            height: Opt { v: h, ok: h != 0 },
            ..Default::default()
        };
        Atom {
            kind: docx_html::AtomKind::AtomImage,
            atom_object: Some(Rc::new(object)),
            ..Default::default()
        }
    }

    #[test]
    fn extents_keep_the_aspect() {
        let p = Picture {
            width: 300,
            height: 200,
            ..Default::default()
        };
        for (w, h, want) in [
            (0, 0, (300, 200)),
            (30, 0, (30, 20)),
            (0, 100, (150, 100)),
            (7, 9, (7, 9)),
            (1, 0, (1, 1)),
        ] {
            assert_eq!(
                extent(&sized(w, h), &p).unwrap(),
                (want.0 * EMU_PER_PX, want.1 * EMU_PER_PX)
            );
        }
        assert_eq!(
            extent(&sized(100001, 1), &p).err().unwrap().to_string(),
            "<img>: an image's width and height are 1 to 100000 pixels"
        );
    }

    #[test]
    fn data_urls() {
        let gif =
            "data:image/GIF;base64,R0lGODlhAgADAIAAAAAAAP///yH5BAEAAAAALAAAAAACAAMAAAIDhI8FADs=";
        let img = decode_image(gif).unwrap();
        assert_eq!(
            (
                img.content_type.as_str(),
                img.ext.as_str(),
                img.width,
                img.height
            ),
            ("image/gif", "gif", 2, 3)
        );
        for (src, want) in [
            (
                "https://e.com/a.png",
                "<img>: an image's src is a data: URL, data:<mime>;base64,<bytes>",
            ),
            (
                "data:image/png,abc",
                "<img>: an image's src is a data: URL, data:<mime>;base64,<bytes>",
            ),
            (
                "data:image/png;charset=x;base64,abc",
                "<img>: an image's src is a data: URL, data:<mime>;base64,<bytes>",
            ),
            (
                "data:image/bmp;base64,AAAA",
                "<img>: an image is PNG, JPEG or GIF (data:image/png, image/jpeg or image/gif); got \"image/bmp\"",
            ),
            (
                "data:image/png;base64,A",
                "<img>: an image's data: URL is not valid base64: illegal base64 data at input byte 0",
            ),
        ] {
            assert_eq!(decode_image(src).err().unwrap().to_string(), want);
        }
    }
}
