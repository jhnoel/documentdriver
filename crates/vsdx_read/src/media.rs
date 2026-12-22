use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// MediaResult is what vsdx media prints (docs/contract.md §1).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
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
/// as read shows it in image (/visio/media/image1.png). Anything else
/// is not_found; a picture whose media part is missing is
/// unreadable_target. The part is streamed, never held whole.
pub fn media(input: &[u8], base: &str, address: &str, w: &mut dyn std::io::Write) -> std::result::Result<MediaResult, gostd::Error> {
    todo!()
}
