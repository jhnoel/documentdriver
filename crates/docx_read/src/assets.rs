use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// assetManifest lists the package's image assets (model.Assets, in URL
/// order): media type, size, the parts holding those bytes, and with
/// payloads (assets read with theirs) a data: URL. aliased gives each
/// asset's url as its alias (assets/iN.<ext>, the src read's markup
/// shows) and its stable URL as asset_url; else url is the stable URL.
pub(crate) fn asset_manifest(assets: &[docx_model::Asset], aliased: bool, payloads: bool) -> Vec<Rc<dyn std::any::Any>> {
    todo!()
}
