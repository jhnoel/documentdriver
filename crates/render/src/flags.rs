use crate::*;
use gostd::{Result, errorf, fmt::q};

/// Result is the JSON result of one render, shared by the CLIs that
/// rasterise through this package: the file written, its size in
/// pixels, the page size in points as the read views format it
/// (geom.FormatNum, as a json.Number), the scale, whether the page
/// was hidden, and the key of numbered marks.
///
/// (Go: `Result`)
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub struct RenderResult {
    #[tag(json = "saved")]
    pub saved: String,
    #[tag(json = "px")]
    pub px: [i64; 2],
    #[tag(json = "size")]
    pub size: [gostd::json::Number; 2],
    /// Region is the part of the page the picture shows, [x, y, w, h] in
    /// points; without it the picture is of the whole page.
    #[tag(json = "region,omitempty")]
    pub region: Vec<gostd::json::Number>,
    #[tag(json = "scale")]
    pub scale: f64,
    #[tag(json = "hidden")]
    pub hidden: bool,
    #[tag(json = "key")]
    pub key: Vec<KeyEntry>,
}

impl gostd::json::ToJson for KeyEntry {
    /// The JSON form of a render result's key: n and id.
    fn to_json(&self, e: &mut gostd::json::Encoder) {
        e.object(|o| {
            o.field("n", &self.n);
            o.field("id", &self.id);
        });
    }
}

/// ParseOverlay parses a --overlay value: a comma-separated list of
/// ids, sites or glue (an empty value selects nothing). It reports a
/// word that is none of those, for the caller to wrap as a usage
/// error on the flag.
pub fn parse_overlay(s: &str) -> Result<Overlay> {
    let mut overlay = Overlay::default();
    for word in s.split(',') {
        match gostd::strings::trim_space(word) {
            "" => {}
            "ids" => overlay.ids = true,
            "sites" => overlay.sites = true,
            "glue" => overlay.glue = true,
            _ => return Err(errorf!("unknown overlay {}: ids, sites or glue", q(word))),
        }
    }
    Ok(overlay)
}

/// ParseScale parses a --scale value as a positive number, for the
/// caller to wrap as a usage error on the flag. The caller supplies
/// DefaultScale when the flag is absent; an empty value is not a
/// positive number. Infinity and NaN (which ParseFloat accepts) are
/// not a positive number either.
pub fn parse_scale(s: &str) -> Result<f64> {
    match gostd::strconv::parse_float(s, 64) {
        Ok(n) if n > 0.0 && n.is_finite() => Ok(n),
        _ => Err(errorf!("--scale is a positive number")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlays() {
        let all = Overlay {
            ids: true,
            sites: true,
            glue: true,
        };
        let ids = Overlay {
            ids: true,
            ..Default::default()
        };
        for (value, want) in [
            ("", Overlay::default()),
            ("ids", ids),
            (
                "sites",
                Overlay {
                    sites: true,
                    ..Default::default()
                },
            ),
            (
                "glue",
                Overlay {
                    glue: true,
                    ..Default::default()
                },
            ),
            ("ids,sites,glue", all),
            ("ids, sites , glue", all),
            ("ids,", ids),
        ] {
            assert_eq!(parse_overlay(value).unwrap(), want, "{value}");
        }
        for value in ["bogus", "id", "IDS", "ids,bogus", "ids sites"] {
            assert!(
                parse_overlay(value)
                    .unwrap_err()
                    .to_string()
                    .contains("unknown overlay"),
                "{value}"
            );
        }
        assert_eq!(
            parse_overlay("bogus").unwrap_err().to_string(),
            r#"unknown overlay "bogus": ids, sites or glue"#
        );
    }

    #[test]
    fn scales() {
        for (value, want) in [("1", 1.0), ("1.5", 1.5), ("0.5", 0.5), ("2e0", 2.0)] {
            assert_eq!(parse_scale(value).unwrap(), want);
        }
        for value in [
            "", "0", "-1", "bogus", "1x", " 1", "Inf", "+Inf", "inf", "Infinity", "NaN", "nan",
            "1e999",
        ] {
            assert_eq!(
                parse_scale(value).unwrap_err().to_string(),
                "--scale is a positive number",
                "{value}"
            );
        }
    }

    #[test]
    fn result_json() {
        let number = |s: &str| gostd::json::Number(s.into());
        let mut result = RenderResult {
            saved: "x.png".into(),
            px: [612, 792],
            size: [number("612"), number("792")],
            scale: 1.0,
            ..Default::default()
        };
        let json = |r: &RenderResult| gostd::json::to_string(r).unwrap();
        assert_eq!(
            json(&result),
            r#"{"saved":"x.png","px":[612,792],"size":[612,792],"scale":1,"hidden":false,"key":[]}"#
        );
        result.key = vec![KeyEntry {
            n: 1,
            id: "page0/s1".into(),
        }];
        assert!(json(&result).contains(r#""key":[{"n":1,"id":"page0/s1"}]"#));
    }
}
