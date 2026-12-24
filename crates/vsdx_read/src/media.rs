use crate::*;
use gostd::hash::Sha256;
use gostd::{Error, Result};
use std::io::{self, Write};
use vsdx_model::HeadWriter;

/// MediaResult is what vsdx media prints (docs/contract.md §1).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct MediaResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "saved")]
    pub saved: String,
    #[tag(json = "image")]
    pub image: String,
    #[tag(json = "type")]
    pub type_: String,
    #[tag(json = "bytes")]
    pub bytes: i64,
    #[tag(json = "sha256")]
    pub sha256: String,
    #[tag(json = "px,omitempty")]
    pub px: Vec<i64>,
}

/// mediaPrefix is the folder of a drawing's media parts.
pub(crate) const MEDIA_PREFIX: &str = "/visio/media/";

/// Media writes the bytes of one image of input to w and returns its
/// facts: address is a picture (page0/s5, master2/s5) or a media part
/// as read shows it in image (/visio/media/image1.png), in any case and
/// with or without the leading slash. Anything else
/// is not_found; a picture whose media part is missing is
/// unreadable_target. The part is streamed, never held whole.
pub fn media(input: &[u8], base: &str, address: &str, w: &mut dyn Write) -> Result<MediaResult> {
    let is_media = opc::part_key(address).starts_with(MEDIA_PREFIX);
    let part = if is_media || address.starts_with('/') {
        if !is_media {
            return Err(cli::err!(
                cli::CODE_NOT_FOUND,
                "",
                "{address} is not a media part of the drawing"
            )
            .into());
        }
        format!("/{}", address.trim_start_matches('/'))
    } else {
        picture_part(input, address)?
    };
    let (pkg, ..) = open_doc(input)?;
    let Some(part) = pkg.named(&part) else {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "", "no media part {part}").into());
    };
    let cannot = |err: Error| unreadable("", &format!("{part} cannot be read"), &err);
    let pt = pkg.part(&part).map_err(cannot)?;
    let type_ = pt.content_type().unwrap_or_default();
    let mut tee = Tee {
        w,
        hash: Sha256::new(),
        head: HeadWriter {
            max: vsdx_model::HEADER_PREFIX,
            ..HeadWriter::default()
        },
    };
    let bytes = pt.write_to(&mut tee).map_err(cannot)?;
    let px = vsdx_model::header_px(&type_, &tee.head.b);
    Ok(MediaResult {
        base: base.into(),
        saved: String::new(),
        sha256: gostd::hex::encode_to_string(&tee.hash.sum()),
        px: px.map(Vec::from).unwrap_or_default(),
        image: part,
        type_,
        bytes,
    })
}

/// picturePart returns the media part of the picture at address.
fn picture_part(input: &[u8], address: &str) -> Result<String> {
    let a = match vsdx_vsd::parse(address) {
        Ok(a) if a.kind == vsdx_vsd::KIND_SHAPE => a,
        _ => {
            return Err(cli::err!(
                cli::CODE_NOT_FOUND,
                "",
                "{address} is not a picture or a media part"
            )
            .into());
        }
    };
    let container = if a.in_master {
        vsdx_vsd::master_id(a.container)
    } else {
        vsdx_vsd::page_id(a.container, a.page_dup)
    };
    let p = page_model(
        input,
        &container,
        &Options {
            ids: vec![address.into()],
            ..Options::default()
        },
    )?;
    let mut part = None;
    let objects = p.objects.borrow().clone();
    for o in objects.iter().filter(|o| o.id == address) {
        let Some(pic) = o.picture.borrow().clone() else {
            if o.kind == vsdx_model::PICTURE {
                return Err(
                    cli::err!(cli::CODE_UNREADABLE_TARGET, "", "{address} cannot be read")
                        .with_detail("its image relationship or part is missing")
                        .into(),
                );
            }
            return Err(cli::err!(cli::CODE_NOT_FOUND, "", "{address} is not a picture").into());
        };
        part = Some(pic.image.clone());
    }
    part.ok_or_else(|| cli::err!(cli::CODE_NOT_FOUND, "", "no {address}: not found").into())
}

/// Tee writes a media part to w, keeping its hash and, for its header,
/// its start.
struct Tee<'a> {
    w: &'a mut dyn Write,
    hash: Sha256,
    head: HeadWriter,
}

impl Write for Tee<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.w.write_all(b)?;
        self.hash.write(b);
        self.head
            .write(b)
            .map_err(|err| io::Error::other(err.to_string()))?;
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.w.flush()
    }
}
