use crate::*;
use gostd::json::Value;

/// assetManifest lists the package's image assets (model.Assets, in URL
/// order): media type, size, the parts holding those bytes, and with
/// payloads (assets read with theirs) a data: URL. aliased gives each
/// asset's url as its alias (assets/iN.<ext>, the src read's markup
/// shows) and its stable URL as asset_url; else url is the stable URL.
pub(crate) fn asset_manifest(
    assets: &[docx_model::Asset],
    aliased: bool,
    payloads: bool,
) -> Vec<Value> {
    let entry = |a: &docx_model::Asset| {
        let mut v = object! { "url" => a.url.as_str(), "mime" => a.mime.as_str(), "size" => a.size, "parts" => a.parts.clone() };
        if aliased {
            v.insert("url".into(), a.alias.as_str().into());
            v.insert("asset_url".into(), a.url.as_str().into());
        }
        if payloads {
            let data = gostd::base64::STD_ENCODING.encode_to_string(&a.data);
            v.insert(
                "data_url".into(),
                format!("data:{};base64,{data}", a.mime).into(),
            );
        }
        Value::Object(v)
    };
    assets.iter().map(entry).collect()
}
