use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// imageInfo is one picture site in run content (docxdriver's
/// media::ImageInfo): its relationship id and display metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ImageInfo {
    pub(crate) rid: Cow<'static, str>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) has_width: bool,
    pub(crate) has_height: bool,
    pub(crate) alt: Cow<'static, str>,
    pub(crate) has_alt: bool,
}

impl ImageInfo {
    /// set_size records the pixel width and height, each absent when it is
    /// none.
    fn set_size(&mut self, width: Option<u32>, height: Option<u32>) {
        (self.width, self.has_width) = (width.unwrap_or(0), width.is_some());
        (self.height, self.has_height) = (height.unwrap_or(0), height.is_some());
    }

    /// set_alt records the alt text, absent when it is none.
    fn set_alt(&mut self, alt: Option<Cow<'static, str>>) {
        self.has_alt = alt.is_some();
        self.alt = alt.unwrap_or_default();
    }
}

/// isImageContainer reports whether a run child can hold a picture.
pub(crate) fn is_image_container(n: impl Into<Option<Node>>) -> bool {
    n.into().is_some_and(|n| {
        ["drawing", "pict", "object"]
            .iter()
            .any(|name| docx_model::is_w(n, name))
            || docx_model::is_local(n, "AlternateContent")
    })
}

/// descendantElements returns all element descendants of n.
pub(crate) fn descendant_elements(n: Node) -> Vec<Node> {
    docx_model::descendants(n, &mut |c| docx_model::is_element(c))
}

/// pictureInfo extracts the picture a container holds: the first a:blip
/// (r:embed, else r:link) or v:imagedata (r:id), DrawingML extent and
/// docPr alt text, else the VML shape's style size and alt or title. A
/// container without a picture (a chart, a shape) gives false.
pub(crate) fn picture_info(c: Node) -> Option<ImageInfo> {
    let c = if docx_model::is_local(c, "AlternateContent") {
        docx_model::alternate_content_branch(c)?
    } else {
        c
    };
    let nodes = descendant_elements(c);
    let (rid, shape) = nodes.iter().find_map(|&n| {
        if docx_model::is_local(n, "blip") {
            let rid = docx_model::attr(n, "embed").or_else(|| docx_model::attr(n, "link"))?;
            return Some((rid, None));
        }
        if docx_model::is_local(n, "imagedata") {
            return Some((docx_model::attr(n, "id")?, n.parent()));
        }
        None
    })?;
    let mut info = ImageInfo {
        rid,
        ..Default::default()
    };
    for &n in &nodes {
        if docx_model::is_local(n, "extent") && !info.has_width {
            info.set_size(
                emu_to_px(docx_model::attr(n, "cx")),
                emu_to_px(docx_model::attr(n, "cy")),
            );
        }
        if docx_model::is_local(n, "docPr") && !info.has_alt {
            info.set_alt(first_non_empty(n, &["descr", "name"]));
        }
    }
    if let Some(shape) = shape {
        if !info.has_width
            && let Some(style) = docx_model::attr(shape, "style")
        {
            info.set_size(
                style_dimension_px(&style, "width"),
                style_dimension_px(&style, "height"),
            );
        }
        if !info.has_alt {
            info.set_alt(first_non_empty(shape, &["alt", "title"]));
        }
    }
    Some(info)
}

/// firstNonEmpty returns the first of the attributes that is present and
/// not empty.
pub(crate) fn first_non_empty(n: Node, names: &[&str]) -> Option<Cow<'static, str>> {
    names
        .iter()
        .filter_map(|a| docx_model::attr(n, a))
        .find(|v| !v.is_empty())
}

/// roundPx rounds a positive pixel size half away from zero, at least 1,
/// saturating like Rust's float to u32 cast.
pub(crate) fn round_px(px: f64) -> u32 {
    // The cast saturates, as in docxdriver.
    px.round().max(1.0) as u32
}

/// emuToPx converts an EMU length to pixels, reporting false for missing or non-positive values.
pub(crate) fn emu_to_px(v: Option<Cow<'static, str>>) -> Option<u32> {
    let emu = parse_rust_f64(&v?)?;
    (emu > 0.0).then(|| round_px(emu / 9525.0))
}

/// styleDimensionPx reads one "name:123.4pt" entry (pt, in, cm, mm, px or
/// no unit) of a VML style string. Like docxdriver, an entry without a
/// colon met before the name ends the search.
pub(crate) fn style_dimension_px(style: &str, name: &str) -> Option<u32> {
    for entry in style.split(';') {
        let (key, value) = entry.split_once(':')?;
        if rust_trim(key) != name {
            continue;
        }
        let value = rust_trim(value);
        let split = value
            .find(|r: char| !r.is_ascii_digit() && r != '.')
            .unwrap_or(value.len());
        let (number, unit) = value.split_at(split);
        let number = parse_rust_f64(number)?;
        let px = match unit {
            "pt" => number * 96.0 / 72.0,
            "in" => number * 96.0,
            "cm" => number * 96.0 / 2.54,
            "mm" => number * 96.0 / 25.4,
            "" | "px" => number,
            _ => return None,
        };
        return (px > 0.0).then(|| round_px(px));
    }
    None
}

/// imageSources maps the part's image relationship ids to asset URLs (for
/// targets that exist with an image extension) and to their target parts.
pub(crate) fn image_sources_(
    pkg: &docx_model::Package,
    part: &str,
) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let (mut urls, mut parts) = (BTreeMap::new(), BTreeMap::new());
    for r in pkg.rels(part).iter() {
        if r.external() || !r.type_.ends_with("/image") || !r.has_id || !r.has_target {
            continue;
        }
        let target = docx_model::resolve_rel_target(part, &r.target);
        if docx_model::image_mime(&target).is_none() {
            // Read all the same: a part that cannot be is noted.
            pkg.get(&target);
        } else if let Some(url) = pkg.asset_url(&target) {
            urls.insert(r.id.clone(), url);
        }
        parts.insert(r.id.clone(), target);
    }
    (urls, parts)
}

/// ImageSources returns the src read's markup gives a picture of part
/// of pkg (no leading slash), by the placeholder's key (model.Placeholder
/// Key: the w:drawing, w:pict, w:object or mc:AlternateContent read
/// shows as an <img>): the image's alias (model.Assets), as the render
/// derives it (pictureInfo, imageSources) and read names it
/// (AliasSources). False for a key read shows as no <img>: no picture,
/// or one whose bytes the package lacks. The part's relationships are
/// read once, the package's assets at the first picture asked for.
pub fn image_sources(
    pkg: &Rc<docx_model::Package>,
    part: &str,
) -> Rc<dyn Fn(Node) -> Option<String>> {
    let (pkg, part) = (pkg.clone(), part.to_string());
    let urls: OnceCell<BTreeMap<String, String>> = OnceCell::new();
    let aliases: OnceCell<BTreeMap<String, String>> = OnceCell::new();
    Rc::new(move |key| {
        if !is_image_container(key) {
            return None;
        }
        let info = picture_info(key)?;
        let url = urls
            .get_or_init(|| image_sources_(&pkg, &part).0)
            .get(&*info.rid)?;
        aliases
            .get_or_init(|| docx_model::asset_aliases(&pkg))
            .get(url)
            .cloned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_sizes() {
        assert_eq!(emu_to_px(Some("9525".into())), Some(1));
        assert_eq!(emu_to_px(Some("1".into())), Some(1));
        assert_eq!(emu_to_px(Some("1e99".into())), Some(u32::MAX));
        assert_eq!(emu_to_px(Some("NaN".into())), None);
        assert_eq!(emu_to_px(Some("-5".into())), None);
        assert_eq!(emu_to_px(None), None);
        assert_eq!(
            style_dimension_px("left:0; width : 72pt;height:1in", "width"),
            Some(96)
        );
        assert_eq!(style_dimension_px("width:2.5", "width"), Some(3));
        assert_eq!(style_dimension_px("junk;width:1in", "width"), None);
        assert_eq!(style_dimension_px("width:1em", "width"), None);
    }
}
