use gostd::strings::{equal_fold, trim_space, trim_suffix};
use gostd::{Result, errorf, path, strconv};
use std::rc::Rc;

const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

const EMU_PT: f64 = 12700.0;

/// SlideInfo locates one slide in its deck.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlideInfo {
    /// part name, e.g. "/ppt/slides/slide3.xml"
    pub part: String,
    /// 0-based position in sldIdLst
    pub index: i64,
    /// number of slides in sldIdLst
    pub count: i64,
    /// the slide has show="0"
    pub hidden: bool,
    /// number of hidden slides in the deck
    pub hiddens: i64,
    /// slide size in points (sldSz)
    pub w: f64,
    pub h: f64,
}

/// Locate maps a slide name ("slide3", or a part name such as
/// "/ppt/slides/slide3.xml") to its place in presentation.xml's sldIdLst and
/// reads the slide size from sldSz.
pub fn locate(pkg: &Rc<opc::Package>, slide: &str) -> Result<SlideInfo> {
    let want = if slide.starts_with('/') {
        slide.to_string()
    } else {
        format!("/ppt/slides/{}.xml", trim_suffix(slide, ".xml"))
    };
    let root = pkg.rels("/")?;
    let mut pres = String::new();
    if let Some(r) = root.by_type(ooxml_ctypes::REL_OFFICE_DOCUMENT).first() {
        pres = root.target_part(r)?;
    }
    if pres.is_empty() {
        return Err(errorf!("render: no presentation part in package"));
    }
    let doc = pkg.part(&pres)?.tree()?;
    let rels = pkg.rels(&pres)?;
    let mut info = SlideInfo {
        index: -1,
        ..Default::default()
    };
    let Some(sz) = doc.root().and_then(|r| r.child(NS_P, "sldSz")) else {
        return Err(errorf!("render: {pres} has no sldSz"));
    };
    let size = |name| emu_attr(sz.attr(name).as_deref()).filter(|&v| v > 0.0);
    let (Some(cx), Some(cy)) = (size("cx"), size("cy")) else {
        return Err(errorf!("render: {pres} has an unreadable sldSz"));
    };
    (info.w, info.h) = (cx / EMU_PT, cy / EMU_PT);
    let Some(lst) = doc.root().and_then(|r| r.child(NS_P, "sldIdLst")) else {
        return Err(errorf!("render: {pres} has no slides"));
    };
    let mut names: Vec<String> = Vec::new();
    for e in lst.elements_seq().filter(|e| e.is(NS_P, "sldId")) {
        let rid = e.attr_ns(NS_R, "id").unwrap_or_default();
        let Some(rel) = rels.get(&rid) else {
            return Err(errorf!("render: sldId {rid} has no relationship"));
        };
        let part = rels.target_part(&rel)?;
        if equal_fold(&part, &want) && info.index < 0 {
            info.index = names.len() as i64;
            info.part = part.clone();
        }
        names.push(part);
    }
    info.count = names.len() as i64;
    if info.index < 0 {
        return Err(errorf!(
            "render: slide {} is not in the presentation (slides: {})",
            gostd::fmt::q(slide),
            short_names(&names).join(", ")
        ));
    }
    for (i, n) in (0..).zip(&names) {
        let d = pkg.part(n)?.tree()?;
        let show = d.root().and_then(|r| r.attr("show"));
        if matches!(show.as_deref(), Some("0" | "false")) {
            info.hiddens += 1;
            info.hidden |= i == info.index;
        }
    }
    Ok(info)
}

/// shortNames returns each part's base name without its .xml suffix.
fn short_names(parts: &[String]) -> Vec<&str> {
    parts
        .iter()
        .map(|p| trim_suffix(path::base(p), ".xml"))
        .collect()
}

/// emuAttr parses an attribute's value as an integer EMU count; none when
/// the attribute is absent or no such count.
fn emu_attr(v: Option<&str>) -> Option<f64> {
    strconv::parse_int(trim_space(v?), 10, 64)
        .ok()
        .map(|n| n as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emu_counts() {
        for (v, want) in [
            (Some(" 12700\n"), Some(12700.0)),
            (Some("-5"), Some(-5.0)),
            (Some("+7"), Some(7.0)),
            (Some("1.5"), None),
            (Some("9223372036854775808"), None),
            (Some(""), None),
            (None, None),
        ] {
            assert_eq!(emu_attr(v), want, "{v:?}");
        }
    }

    #[test]
    fn names() {
        let parts = ["/ppt/slides/slide3.xml", "/x/y.XML", ""].map(String::from);
        assert_eq!(short_names(&parts), ["slide3", "y.XML", "."]);
    }
}
