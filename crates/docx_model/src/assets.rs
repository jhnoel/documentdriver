use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// AssetURL is the stable URL of an image part's bytes:
/// "assets/<sha256 hex of b>.<ImageExt(part)>".
pub fn asset_url(part: &str, b: &[u8]) -> String {
    todo!()
}

/// Asset is one image of a package as read lists it: the image parts
/// whose bytes and extension are the same share one asset.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Asset {
    /// URL is the asset's stable URL (AssetURL), the same for every part
    /// holding its bytes.
    pub url: String,
    /// Alias is the short name read's markup gives the image in an
    /// <img src>: "assets/i<n>.<ext>", n counting the package's assets
    /// from 1 in URL order. It names the image within this package only.
    pub alias: RefCell<String>,
    /// MIME and Size are the media type and byte count of the last of
    /// Parts (in package order) to hold the bytes.
    pub mime: RefCell<String>,
    pub size: Cell<i64>,
    /// Parts are the image parts holding the bytes, sorted.
    pub parts: RefCell<Vec<String>>,
    /// Data is the last part's bytes, when Assets was asked for them.
    pub data: RefCell<Vec<u8>>,
}

/// Assets lists the image parts of pkg (those ImageMIME names) as
/// assets, in URL order, each with its alias (the one derivation of
/// read's assets/iN names, which header.set and paragraph.replace
/// resolve against the document): parts with identical bytes and
/// extension share an asset, which takes the media type and size of the
/// last of them, and its bytes too when payloads is set. A part that
/// cannot be read is left out (pkg.Get notes it).
pub fn assets(pkg: &Package, payloads: bool) -> Vec<Asset> {
    todo!()
}

/// AssetAliases maps the URL of each asset of pkg (Assets) to its alias.
pub fn asset_aliases(pkg: &Package) -> std::collections::BTreeMap<String, String> {
    todo!()
}

/// Aliases maps the URL of each of assets to its alias.
pub fn aliases(assets: &[Asset]) -> std::collections::BTreeMap<String, String> {
    todo!()
}
