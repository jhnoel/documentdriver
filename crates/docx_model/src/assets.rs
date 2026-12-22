use crate::*;
use std::collections::BTreeMap;

/// AssetURL is the stable URL of an image part's bytes:
/// "assets/<sha256 hex of b>.<ImageExt(part)>".
pub fn asset_url(part: &str, b: &[u8]) -> String {
    digest_url(part, &gostd::hash::sha256(b))
}

/// The [`asset_url`] of an image part whose bytes have the SHA-256 sum.
fn digest_url(part: &str, sum: &[u8; 32]) -> String {
    format!(
        "assets/{}.{}",
        gostd::hex::encode_to_string(sum),
        image_ext(part)
    )
}

impl Package {
    /// The [`asset_url`] and the length of the part called name; None, noted,
    /// where [`Package::get`] is.
    fn asset(&self, name: &str) -> Option<(String, i64)> {
        let (sum, len) = self.readable(name, |p| p.digest())?;
        Some((digest_url(name, &sum), len))
    }

    /// The [`asset_url`] of the part called name, without its bytes; None,
    /// noted, where [`Package::get`] is.
    pub fn asset_url(&self, name: &str) -> Option<String> {
        self.asset(name).map(|(url, _)| url)
    }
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
    pub alias: String,
    /// MIME and Size are the media type and byte count of the last of
    /// Parts (in package order) to hold the bytes.
    pub mime: String,
    pub size: i64,
    /// Parts are the image parts holding the bytes, sorted.
    pub parts: Vec<String>,
    /// Data is the last part's bytes, when Assets was asked for them; else
    /// empty.
    pub data: Vec<u8>,
}

/// Assets lists the image parts of pkg (those ImageMIME names) as
/// assets, in URL order, each with its alias (the one derivation of
/// read's assets/iN names, which header.set and paragraph.replace
/// resolve against the document): parts with identical bytes and
/// extension share an asset, which takes the media type and size of the
/// last of them, and its bytes too when payloads is set. A part that
/// cannot be read is left out (pkg.Get notes it).
pub fn assets(pkg: &Package, payloads: bool) -> Vec<Asset> {
    let mut by_url: BTreeMap<String, Asset> = BTreeMap::new();
    for name in &pkg.names {
        let Some(mime) = image_mime(name) else {
            continue;
        };
        let Some((url, size)) = pkg.asset(name) else {
            continue;
        };
        let a = by_url.entry(url).or_default();
        a.mime = mime.to_string();
        a.size = size;
        a.parts.push(name.clone());
        if payloads {
            a.data = pkg.get(name).unwrap_or_default();
        }
    }
    let mut out = Vec::with_capacity(by_url.len());
    for (i, (url, mut a)) in by_url.into_iter().enumerate() {
        a.parts.sort_unstable();
        a.alias = format!("assets/i{}.{}", i + 1, image_ext(&url));
        a.url = url;
        out.push(a);
    }
    out
}

/// AssetAliases maps the URL of each asset of pkg (Assets) to its alias.
pub fn asset_aliases(pkg: &Package) -> BTreeMap<String, String> {
    aliases(&assets(pkg, false))
}

/// Aliases maps the URL of each of assets to its alias.
pub fn aliases(assets: &[Asset]) -> BTreeMap<String, String> {
    assets
        .iter()
        .map(|a| (a.url.clone(), a.alias.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_share_bytes() {
        let member = |name: &str, body: &str| opc::ZipMember {
            name: name.into(),
            body: body.into(),
        };
        let b = opc::build_zip(&[
            member("word/media/b.png", "same"),
            member("word/media/a.png", "same"),
            member("word/media/c.JPG", "same"),
            member("word/media/d.png", "other"),
            member("word/media/e.emf", "not listed"),
        ])
        .unwrap();
        let pkg = open(&b).unwrap();
        let got = assets(&pkg, true);
        let want = BTreeMap::from([
            (
                asset_url("a.png", b"same"),
                vec!["word/media/a.png", "word/media/b.png"],
            ),
            (asset_url("c.jpg", b"same"), vec!["word/media/c.JPG"]),
            (asset_url("d.png", b"other"), vec!["word/media/d.png"]),
        ]);
        assert_eq!(got.len(), want.len());
        for (i, (a, (url, parts))) in got.iter().zip(&want).enumerate() {
            assert_eq!(
                (
                    &a.url,
                    a.parts.iter().map(String::as_str).collect::<Vec<_>>()
                ),
                (url, parts.clone())
            );
            assert_eq!(a.alias, format!("assets/i{}.{}", i + 1, image_ext(url)));
            assert_eq!(a.size, a.data.len() as i64);
        }
        assert!(assets(&pkg, false).iter().all(|a| a.data.is_empty()));
    }
}
