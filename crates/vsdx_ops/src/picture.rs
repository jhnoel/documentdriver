use crate::*;
use gostd::errors::path_error;
use gostd::{Error, Result, hash, path, strconv, strings};
use ooxml_ctypes::{CT_IMAGE_JPEG, CT_IMAGE_PNG, REL_IMAGE};
use ooxml_tree::Node;
use std::collections::BTreeSet;
use std::rc::Rc;
use vsdx_edit::EditCell;

// Image limits (docs/contract.md §3, Pictures).
pub(crate) const MAX_IMAGE_FILE: u64 = 16 << 20;
pub(crate) const MAX_IMAGE_PLAN: i64 = 64 << 20;
pub(crate) const MAX_IMAGE_PIXEL: i64 = 16384;
pub(crate) const MEDIA_DIR: &str = "/visio/media/";

/// imageInput is an image a plan names: the bytes of a local file
/// (file), or a media part of the drawing (part, checked when the op
/// runs).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ImageInput {
    pub(crate) file: bool,
    pub(crate) data: Vec<u8>,
    pub(crate) part: String,
    pub(crate) content_type: &'static str,
    pub(crate) ext: &'static str,
    pub(crate) compression: &'static str,
    pub(crate) px: [i64; 2],
}

/// An image format: its signature, content type, extension and
/// CompressionType.
type ImageFormat = (&'static [u8], &'static str, &'static str, &'static str);

/// imageFormats are the formats vsdx writes, from the bytes' signature:
/// the content type and extension are the MS-VSDX/OPC registrations
/// (image/png, image/jpeg) the Visio-authored V18 sample uses for JPEG
/// (Default Extension "jpeg"), and CompressionType the token Visio
/// stores on ForeignData (V18: JPEG; PNG by the same pattern).
pub(crate) static IMAGE_FORMATS: [ImageFormat; 2] = [
    (b"\x89PNG\r\n\x1a\n", CT_IMAGE_PNG, "png", "PNG"),
    (b"\xff\xd8\xff", CT_IMAGE_JPEG, "jpeg", "JPEG"),
];

/// CheckImages reads and checks every image file a plan names, and
/// every crop, before the document opens (docs/contract.md §3,
/// Pictures), returning every fault together: a file that is missing,
/// unreadable or not regular is io; a file over 16 MiB, a format other
/// than PNG or JPEG, a header that does not decode, a side over 16,384
/// pixels, files over 64 MiB together, and a crop out of range are
/// invalid_operation. A value under /visio/media/ that names no file is
/// a media part, checked when the op runs.
pub fn check_images(p: Option<&Plan>) -> cli::Errors {
    let mut errs = cli::Errors::default();
    let mut total = 0;
    for (i, s) in p.iter().flat_map(|p| &p.ops).enumerate() {
        let (img, crop, dst) = if let Some(v) = spec_as::<ObjectAddSpec>(&**s) {
            (Some(&v.image).filter(|v| !v.is_empty()), &v.crop, &v.img)
        } else if let Some(v) = spec_as::<ObjectSetSpec>(&**s) {
            (v.image.as_ref(), &v.crop, &v.img)
        } else {
            continue;
        };
        let at = cli::index("ops", i as i64);
        if dst.borrow().is_some() {
            continue; // checked already (ParsePlan, then apply.Run)
        }
        if let Some(msg) = crop.as_deref().and_then(crop_fault) {
            errs.push(cli::Error::new(
                cli::CODE_INVALID_OPERATION,
                &cli::join(&at, "crop"),
                msg,
            ));
        }
        let Some(img) = img else {
            continue;
        };
        let at = cli::join(&at, "image");
        match load_image(img) {
            Err(e) => errs.push(cli::Error { path: at, ..*e }),
            Ok((input, n)) => {
                total += n;
                if total > MAX_IMAGE_PLAN {
                    errs.push(cli::err!(
                        cli::CODE_INVALID_OPERATION,
                        at,
                        "the plan's image files hold more than 64 MiB together"
                    ));
                    continue;
                }
                dst.replace(Some(Rc::new(input)));
            }
        }
    }
    errs
}

/// cropFault checks a crop [l, t, r, b]: each from 0 to under 100, l+r
/// and t+b under 100.
pub(crate) fn crop_fault(c: &[f64]) -> Option<&'static str> {
    let &[l, t, r, b] = c else {
        return Some("crop must be [l, t, r, b]");
    };
    if c.iter().any(|v| !(*v >= 0.0 && *v < 100.0)) {
        return Some("each crop side must be from 0 to under 100 percent");
    }
    if l + r >= 100.0 || t + b >= 100.0 {
        return Some("crop l + r and t + b must be under 100 percent");
    }
    None
}

/// under_media reports whether value is under /visio/media/, in any case.
fn under_media(value: &str) -> bool {
    strings::to_lower(value).starts_with(MEDIA_DIR)
}

/// loadImage reads and checks the file at value (a path as the
/// operating system resolves it), or returns a media-part reference
/// when value is under /visio/media/ and names no file. Its errors have
/// no path.
pub(crate) fn load_image(value: &str) -> std::result::Result<(ImageInput, i64), Box<cli::Error>> {
    let io = |e: Error| Box::new(cli::err!(cli::CODE_IO, "", "image {value}: {e}"));
    // A NUL cannot reach the system: Go reports it as EINVAL.
    let stat = if value.contains('\0') {
        Err(std::io::Error::from_raw_os_error(22))
    } else {
        std::fs::metadata(gostd::os::path(value))
    };
    let st = match stat {
        Ok(st) => st,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && under_media(value) => {
            return Ok((
                ImageInput {
                    part: value.to_string(),
                    ..Default::default()
                },
                0,
            ));
        }
        Err(e) => return Err(io(path_error("stat", value, e))),
    };
    if !st.is_file() {
        return Err(cli::err!(cli::CODE_IO, "", "image {value} is not a regular file").into());
    }
    if st.len() > MAX_IMAGE_FILE {
        return Err(cli::err!(
            cli::CODE_INVALID_OPERATION,
            "",
            "image {value} is over 16 MiB"
        )
        .into());
    }
    let b = std::fs::read(gostd::os::path(value)).map_err(|e| io(path_error("open", value, e)))?;
    let n = b.len() as i64;
    let mut input = sniff_image(b).map_err(|e| {
        Box::new(cli::err!(
            cli::CODE_INVALID_OPERATION,
            "",
            "image {value}: {e}"
        ))
    })?;
    input.file = true;
    if under_media(value) {
        input.part = value.to_string();
    }
    Ok((input, n))
}

/// sniffImage identifies PNG or JPEG bytes by signature and decodes
/// the header's pixel size.
pub(crate) fn sniff_image(b: Vec<u8>) -> Result<ImageInput> {
    let Some(&(_, content_type, ext, compression)) =
        IMAGE_FORMATS.iter().find(|f| b.starts_with(f.0))
    else {
        gostd::bail!("not a PNG or JPEG image (from the bytes' signature)");
    };
    let Ok((cfg, _)) = gostd::image::decode_config(&b) else {
        gostd::bail!("the header does not decode");
    };
    let side = 1..=MAX_IMAGE_PIXEL;
    if !side.contains(&cfg.width) || !side.contains(&cfg.height) {
        gostd::bail!("width and height must be 1 to 16,384 pixels");
    }
    Ok(ImageInput {
        file: false,
        data: b,
        part: String::new(),
        content_type,
        ext,
        compression,
        px: [cfg.width, cfg.height],
    })
}

/// resolveImage completes a plan image against the drawing: a media
/// part reference must name a PNG or JPEG part (not_found otherwise);
/// a file whose value also names an existing part is refused.
pub(crate) fn resolve_image(
    ws: &vsdx_edit::Workspace,
    in_: &Rc<ImageInput>,
) -> Result<Rc<ImageInput>> {
    let pkg = ws.package();
    let part = &in_.part;
    if in_.file {
        if !part.is_empty() && pkg.has(part) {
            return Err(cli::err!(
                cli::CODE_INVALID_OPERATION,
                "image",
                "{part} names both a media part and a file"
            )
            .into());
        }
        return Ok(in_.clone());
    }
    if !pkg.has(part) {
        return Err(cli::err!(
            cli::CODE_NOT_FOUND,
            "image",
            "no media part {part} and no such file"
        )
        .into());
    }
    let unreadable = |e: Error| {
        Error::of(vsdx_edit::Unreadable {
            target: part.clone(),
            detail: e.to_string(),
        })
    };
    let mut buf = Vec::new();
    pkg.part(part)
        .map_err(unreadable)?
        .write_to(&mut buf)
        .map_err(unreadable)?;
    let mut out = sniff_image(buf)
        .map_err(|e| cli::err!(cli::CODE_OPERATION_FAILED, "image", "{part}: {e}"))?;
    out.part = part.clone();
    Ok(Rc::new(out))
}

/// HashWriter hashes what is written to it.
struct HashWriter(hash::Sha256);

impl std::io::Write for HashWriter {
    /// write adds b to the hash.
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.write(b);
        Ok(b.len())
    }
    /// flush does nothing.
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// mediaFor returns the media part holding in's bytes: an existing part
/// under /visio/media/ with the same SHA-256 and content type, else a
/// new /visio/media/imageN.<ext> (N one more than the largest imageN of
/// any part or relationship target), with the content-type Default for
/// the extension added when the drawing has none.
pub(crate) fn media_for(ws: &vsdx_edit::Workspace, in_: &ImageInput) -> Result<String> {
    if !in_.file {
        return Ok(in_.part.clone());
    }
    let pkg = ws.package();
    let want = hash::sha256(&in_.data);
    let mut largest = 0;
    let names = pkg.names();
    for name in &names {
        largest = largest.max(image_number(name).unwrap_or(0));
        if !under_media(name) {
            continue;
        }
        let Ok(pt) = pkg.part(name) else {
            continue;
        };
        if pt.content_type().unwrap_or_default() != in_.content_type {
            continue;
        }
        let mut h = HashWriter(hash::Sha256::new());
        if pt.write_to(&mut h).is_ok() && h.0.sum() == want {
            return Ok(name.clone());
        }
    }
    for name in names.iter().filter(|n| n.ends_with(".rels")) {
        let Ok(rels) = pkg.rels(&rels_source(name)) else {
            continue;
        };
        for rel in rels.all() {
            if let Ok(t) = rels.target_part(&rel) {
                largest = largest.max(image_number(&t).unwrap_or(0));
            }
        }
    }
    let name = format!("{MEDIA_DIR}image{}.{}", largest.wrapping_add(1), in_.ext);
    let ct = pkg.content_types()?;
    if ct.default(in_.ext).is_none() {
        ct.set_default(in_.ext, in_.content_type)?;
    }
    ws.add_part(&name, &in_.data, in_.content_type)?;
    Ok(name)
}

/// relsSource returns the source part of a relationships part name.
pub(crate) fn rels_source(name: &str) -> String {
    let (dir, file) = path::split(name);
    let dir = strings::trim_suffix(dir, "_rels/");
    if dir == "/" && file == ".rels" {
        return "/".to_string();
    }
    format!("{dir}{}", strings::trim_suffix(file, ".rels"))
}

/// imageNumber reports N of a /visio/media/imageN.<ext> name.
pub(crate) fn image_number(name: &str) -> Option<i64> {
    let lower = strings::to_lower(name);
    let rest = lower.strip_prefix(MEDIA_DIR)?.strip_prefix("image")?;
    strconv::atoi(strings::cut(rest, ".").0)
        .ok()
        .filter(|n| *n >= 0)
}

/// pageImageRel returns the page part's image relationship to media,
/// adding one with a relative target when the page has none.
pub(crate) fn page_image_rel(
    ws: &vsdx_edit::Workspace,
    page_part: &str,
    media: &str,
) -> Result<String> {
    let rels = ws.package().rels(page_part)?;
    let key = opc::part_key(media);
    for rel in rels.by_type(REL_IMAGE) {
        if rels
            .target_part(&rel)
            .is_ok_and(|t| opc::part_key(&t) == key)
        {
            return Ok(rel.id);
        }
    }
    ws.add_rel(page_part, REL_IMAGE, &rel_target(page_part, media))
}

/// relTarget is media relative to the folder of source.
pub(crate) fn rel_target(source: &str, media: &str) -> String {
    let dir = path::dir(source);
    let from = strings::split(strings::trim(&dir, "/"), "/");
    let to = strings::split(strings::trim(media, "/"), "/");
    let shared = from
        .iter()
        .zip(&to[..to.len() - 1])
        .take_while(|(a, b)| a == b)
        .count();
    "../".repeat(from.len() - shared) + &to[shared..].join("/")
}

/// releaseMedia removes the page's image relationships among ids that
/// no shape of the page uses any more, and each released target part
/// that no relationship of the package targets; it returns the parts
/// it removed.
pub(crate) fn release_media(
    ws: &vsdx_edit::Workspace,
    page_part: &str,
    root: Node,
    ids: &[String],
) -> Result<Vec<String>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let used: BTreeSet<String> = picture_rel_ids(root).into_iter().collect();
    let pkg = ws.package();
    let rels = pkg.rels(page_part)?;
    let mut targets = Vec::new();
    for id in ids.iter().filter(|id| !used.contains(*id)) {
        let Some(rel) = rels.get(id).filter(|rel| rel.type_ == REL_IMAGE) else {
            continue;
        };
        targets.extend(rels.target_part(&rel));
        ws.remove_rel(page_part, id)?;
    }
    let mut removed = Vec::new();
    for t in targets {
        if targeted_anywhere(&pkg, &t) || !pkg.has(&t) {
            continue;
        }
        ws.delete_part(&t)?;
        removed.push(t);
    }
    Ok(removed)
}

/// targetedAnywhere reports whether any relationship of pkg targets
/// part.
pub(crate) fn targeted_anywhere(pkg: &Rc<opc::Package>, part: &str) -> bool {
    let key = opc::part_key(part);
    pkg.names()
        .iter()
        .filter(|n| n.ends_with(".rels"))
        .any(|name| {
            pkg.rels(&rels_source(name)).is_ok_and(|rels| {
                rels.all().iter().any(|rel| {
                    rels.target_part(rel)
                        .is_ok_and(|t| opc::part_key(&t) == key)
                })
            })
        })
}

/// pictureRelIDs returns the image relationship ids the ForeignData
/// elements under n use.
pub(crate) fn picture_rel_ids(n: Node) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    n.walk(&mut |c| {
        if c.local() == vsdx_vsd::ELEM_FOREIGN_DATA {
            let id = foreign_rel_id(c);
            if !id.is_empty() && seen.insert(id.clone()) {
                out.push(id);
            }
        }
        true
    });
    out
}

/// cropCells returns the Img cells of crop c on a picture of width w
/// and height h inches, in the corpus's formula forms:
/// ImgWidth = Width*100/(100-l-r), ImgOffsetX = ImgWidth*(-l/100),
/// ImgHeight = Height*100/(100-t-b), ImgOffsetY = ImgHeight*(-b/100).
pub(crate) fn crop_cells(c: &[f64; 4], w: f64, h: f64) -> Vec<EditCell> {
    let &[l, t, r, b] = c;
    let (kw, kh) = (100.0 / (100.0 - l - r), 100.0 / (100.0 - t - b));
    let (ox, oy) = (-l / 100.0, -b / 100.0);
    let (iw, ih) = (w * kw, h * kh);
    let cell = |n: &str, v: f64, of: &str, k: f64| EditCell {
        n: n.to_string(),
        v: vsdx_vsd::format_inches(v),
        f: format!("{of}*{}", vsdx_vsd::format_inches(k)),
        ..Default::default()
    };
    vec![
        cell("ImgOffsetX", iw * ox, "ImgWidth", ox),
        cell("ImgOffsetY", ih * oy, "ImgHeight", oy),
        cell("ImgWidth", iw, "Width", kw),
        cell("ImgHeight", ih, "Height", kh),
    ]
}

/// foreignDataXML is the ForeignData element of a picture, in the form
/// of the Visio-authored V18 sample (ForeignType Bitmap and
/// CompressionType, one Rel; MS-VSDX ForeignData_Type, visio.xsd
/// lines 4298-4312).
pub(crate) fn foreign_data_xml(compression: &str, rel_id: &str) -> Vec<u8> {
    format!("<ForeignData ForeignType='Bitmap' CompressionType='{compression}'><Rel r:id='{rel_id}'/></ForeignData>").into_bytes()
}

/// foreignRelID returns the r:id of a ForeignData element's Rel child.
pub(crate) fn foreign_rel_id(foreign: Node) -> String {
    foreign
        .elements_seq()
        .filter(|c| c.local() == vsdx_vsd::ELEM_REL)
        .find_map(|c| c.attr_ns(vsdx_vsd::NS_REL, "id"))
        .unwrap_or_default()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_media() {
        assert_eq!(rels_source("/_rels/.rels"), "/");
        assert_eq!(
            rels_source("/visio/pages/_rels/page1.xml.rels"),
            "/visio/pages/page1.xml"
        );
        assert_eq!(
            rel_target("/visio/pages/page1.xml", "/visio/media/image1.png"),
            "../media/image1.png"
        );
        assert_eq!(
            rel_target("/page1.xml", "/visio/media/image1.png"),
            "../visio/media/image1.png"
        );
        assert_eq!(image_number("/Visio/media/Image12.PNG"), Some(12));
        assert_eq!(image_number("/visio/media/image.png"), None);
        assert_eq!(image_number("/visio/media/image-1.png"), None);
        assert_eq!(image_number("/visio/media/pic1.png"), None);
    }

    #[test]
    fn checks_crops() {
        assert_eq!(crop_fault(&[0.0, 0.0, 0.0, 0.0]), None);
        assert!(crop_fault(&[]).is_some());
        assert!(crop_fault(&[f64::NAN, 0.0, 0.0, 0.0]).is_some());
        assert!(crop_fault(&[50.0, 0.0, 50.0, 0.0]).is_some());
        let cells = crop_cells(&[25.0, 0.0, 25.0, 50.0], 2.0, 1.0);
        let got: Vec<_> = cells
            .iter()
            .map(|c| (c.n.as_str(), c.v.as_str(), c.f.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("ImgOffsetX", "-1", "ImgWidth*-0.25"),
                ("ImgOffsetY", "-1", "ImgHeight*-0.5"),
                ("ImgWidth", "4", "Width*2"),
                ("ImgHeight", "2", "Height*2"),
            ]
        );
    }

    #[test]
    fn sniffs_signatures() {
        assert_eq!(
            sniff_image(b"GIF89a".to_vec()).unwrap_err().to_string(),
            "not a PNG or JPEG image (from the bytes' signature)"
        );
        assert_eq!(
            sniff_image(b"\x89PNG\r\n\x1a\nxx".to_vec())
                .unwrap_err()
                .to_string(),
            "the header does not decode"
        );
        assert_eq!(
            sniff_image(b"\xff\xd8\xff".to_vec())
                .unwrap_err()
                .to_string(),
            "the header does not decode"
        );
    }

    #[test]
    fn refuses_missing_files() {
        assert_eq!(
            load_image("no-such.png").unwrap_err().message,
            "image no-such.png: stat no-such.png: no such file or directory"
        );
        assert_eq!(
            load_image("/Visio/media/none.png").unwrap().0.part,
            "/Visio/media/none.png"
        );
        assert_eq!(
            load_image("\0").unwrap_err().message,
            "image \0: stat \0: invalid argument"
        );
    }
}
