use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::LazyLock;

use gostd::Result;
use gostd::fmt::q;
use pptx_derive::{PicFill, Val};
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;
use pptx_show as show;

use crate::*;

// Picture codecs: the image and SVG parts a p:pic shows (a:blip r:embed
// and the asvg:svgBlip extension), its blip fill (crop, fill mode, fill
// rectangle) and its locks. Each reads with the derive call the read
// model makes and shows through internal/pptx/show, as the JSON view does.

pub(crate) static PATH_BLIP_FILL: LazyLock<edit::Path> =
    LazyLock::new(|| ooxml_edit::Path(vec![edit::p("blipFill")]));
pub(crate) static PATH_BLIP: LazyLock<edit::Path> =
    LazyLock::new(|| sub(&PATH_BLIP_FILL, edit::a("blip")));
pub(crate) static PATH_SRC_RECT: LazyLock<edit::Path> =
    LazyLock::new(|| sub(&PATH_BLIP_FILL, edit::a("srcRect")));
pub(crate) static PATH_STRETCH: LazyLock<edit::Path> =
    LazyLock::new(|| sub(&PATH_BLIP_FILL, edit::a("stretch")));
pub(crate) static PATH_FILL_RECT: LazyLock<edit::Path> =
    LazyLock::new(|| sub(&PATH_STRETCH, edit::a("fillRect")));
pub(crate) static PATH_C_NV_PIC_PR: LazyLock<edit::Path> =
    LazyLock::new(|| ooxml_edit::Path(vec![edit::p("nvPicPr"), edit::p("cNvPicPr")]));
pub(crate) static PATH_PIC_LOCKS: LazyLock<edit::Path> =
    LazyLock::new(|| sub(&PATH_C_NV_PIC_PR, edit::a("picLocks")));

/// pictures fails unless the object is a picture in every
/// mc:AlternateContent branch: a picture whose other branch is a graphic
/// frame (a 3D model, say) cannot take the same change there.
pub(crate) fn pictures(h: &Handle, what: &str) -> Result<()> {
    let k = h.kind();
    if k != "pic" {
        let e = err_no_property();
        gostd::bail!(wrap e; "{e}: a {} has no {what}", edit::kind_name(&k));
    }
    for i in 1..h.branches() {
        let k = h.elem(i).local();
        if k != "pic" {
            let e = edit::err_branch();
            gostd::bail!(wrap e; "{e}: one of the object's mc:AlternateContent versions is a {}, not a picture", edit::kind_name(k));
        }
    }
    Ok(())
}

/// notPicture returns the reason a value is missing when branch i is not a
/// picture.
pub(crate) fn not_picture(h: &Handle, i: i64) -> Option<String> {
    let k = h.elem(i).local();
    (k != "pic").then(|| format!("a {} is not a picture", edit::kind_name(k)))
}

/// MediaRefs resolves a picture's relationships on its slide: the part an
/// embedding relationship id targets, and the id of a relationship from
/// the slide to a media part (an existing one, or one it adds).
pub trait MediaRefs {
    fn target(&self, rid: &str) -> Option<String>;
    fn embed(&self, part: &str) -> Result<String>;
}

/// Image returns the codec of a picture's image part: the target of its
/// a:blip's r:embed, shown as the part name. Writing a part sets r:embed
/// to a relationship to it (refs.Embed); the part must exist.
pub fn image(refs: Rc<dyn MediaRefs>) -> Codec<String> {
    let rrefs = refs.clone();
    Codec {
        name: "image".into(),
        read: Rc::new(move |h: &Handle, i| {
            if let Some(reason) = not_picture(h, i) {
                return pptx_derive::missing(&reason);
            }
            let Some(blip) = h.find_in(i, &PATH_BLIP) else {
                return pptx_derive::missing("no a:blip");
            };
            let Some(rid) = pptx_derive::attr_ns(blip, pptx_derive::REL, "embed") else {
                return pptx_derive::missing("the a:blip embeds nothing");
            };
            match rrefs.target(&rid) {
                Some(t) => pptx_derive::got(&t, pptx_derive::FROM_SLIDE),
                None => pptx_derive::missing(&format!("relationship {rid} not found")),
            }
        }),
        write: Rc::new(move |h: &Handle, part: &String| {
            pictures(h, "image; pictures do")?;
            for i in 0..h.branches() {
                if let Some(blip) = h.find_in(i, &PATH_BLIP)
                    && pptx_derive::attr_ns(blip, pptx_derive::REL, "link").is_some()
                {
                    let e = err_read_only();
                    gostd::bail!(wrap e; "{e}: a linked image (r:link) is not replaced");
                }
            }
            let rid = refs.embed(part)?;
            h.ensure(&edit::Path::default(), &edit::p("blipFill"))?;
            h.ensure(&PATH_BLIP_FILL, &edit::a("blip"))?;
            h.set_rel_attr(&PATH_BLIP, "embed", &rid)
        }),
        show: Rc::new(String::clone),
    }
}

/// SVG returns the codec of a picture's SVG part: the target of the
/// asvg:svgBlip in its a:blip's SVG extension, "" when it has none (shown
/// as none). Writing a part sets the svgBlip's r:embed, adding the
/// extension as PowerPoint writes it when there is none; writing "" removes
/// the extension.
pub fn svg(refs: Rc<dyn MediaRefs>) -> Codec<String> {
    let rrefs = refs.clone();
    Codec {
        name: "svg".into(),
        read: Rc::new(move |h: &Handle, i| {
            if let Some(reason) = not_picture(h, i) {
                return pptx_derive::missing(&reason);
            }
            let Some(sb) = h.ext_child(
                i,
                &PATH_BLIP,
                pptx_derive::SVG_BLIP_EXT,
                pptx_derive::SVGNS,
                "svgBlip",
            ) else {
                return pptx_derive::got(&String::new(), pptx_derive::FROM_SLIDE);
            };
            let Some(rid) = pptx_derive::attr_ns(sb, pptx_derive::REL, "embed") else {
                return pptx_derive::missing("asvg:svgBlip without r:embed");
            };
            match rrefs.target(&rid) {
                Some(t) => pptx_derive::got(&t, pptx_derive::FROM_SLIDE),
                None => pptx_derive::missing(&format!("relationship {rid} not found")),
            }
        }),
        write: Rc::new(move |h: &Handle, part: &String| {
            pictures(h, "SVG; pictures do")?;
            if part.is_empty() {
                return h.remove_ext(&PATH_BLIP, pptx_derive::SVG_BLIP_EXT);
            }
            let rid = refs.embed(part)?;
            if h.ext_child(
                0,
                &PATH_BLIP,
                pptx_derive::SVG_BLIP_EXT,
                pptx_derive::SVGNS,
                "svgBlip",
            )
            .is_some()
            {
                return h.set_ext_rel_attr(
                    &PATH_BLIP,
                    pptx_derive::SVG_BLIP_EXT,
                    pptx_derive::SVGNS,
                    "svgBlip",
                    "embed",
                    &rid,
                );
            }
            // As PowerPoint 16 writes it (059_crop-images.pptx): the
            // extension declares asvg on the svgBlip itself.
            let frag = format!(
                r#"<asvg:svgBlip xmlns:asvg="{}" r:embed="{rid}"/>"#,
                pptx_derive::SVGNS
            );
            let ns = BTreeMap::from([("r".to_string(), pptx_derive::REL[0].to_string())]);
            h.append_ext(&PATH_BLIP, pptx_derive::SVG_BLIP_EXT, frag.as_bytes(), &ns)
        }),
        show: Rc::new(|v: &String| {
            if v.is_empty() {
                "none".to_string()
            } else {
                v.clone()
            }
        }),
    }
}

/// ShowPicFill shows a blip fill in one string, the views' values: crop,
/// fit and fill rectangle.
pub fn show_pic_fill(f: &PicFill) -> String {
    let rect = |r: Option<[i64; 4]>| {
        r.map_or_else(
            || "none".to_string(),
            |r| show::rect(r).as_str().to_string(),
        )
    };
    format!(
        "crop={} fit={} fillRect={}",
        rect(f.crop),
        f.fit,
        rect(f.fill_rect)
    )
}

/// PicFill returns the codec of a picture's blip fill: crop (a:srcRect),
/// fill mode (a:stretch or a:tile) and the stretch's fill rectangle
/// (a:fillRect). A write sets only what differs from what is shown: an
/// attribute whose value is wanted stays as written; a side wanted 0 is
/// removed (the schema default); a nil crop or fill rectangle removes the
/// element. The fill mode can become stretch, never tile (the tile's
/// offset, scale, alignment and flip are not modelled), and cannot be
/// unset.
pub fn pic_fill() -> Codec<PicFill> {
    Codec {
        name: "crop".into(),
        read: Rc::new(read_blip_fill),
        write: Rc::new(write_pic_fill),
        show: Rc::new(show_pic_fill),
    }
}

/// read_blip_fill reads branch i's crop, fill mode and fill rectangle.
fn read_blip_fill(h: &Handle, i: i64) -> Val<PicFill> {
    if let Some(reason) = not_picture(h, i) {
        return pptx_derive::missing(&reason);
    }
    let Some(bf) = h.find_in(i, &PATH_BLIP_FILL) else {
        return pptx_derive::missing("no p:blipFill");
    };
    match pptx_derive::read_pic_fill(bf) {
        Ok(f) => pptx_derive::got(&f, pptx_derive::FROM_SLIDE),
        Err(err) => pptx_derive::missing(&err.to_string()),
    }
}

/// writePicFill writes the wanted picture crop, fill mode, and fill rectangle.
pub(crate) fn write_pic_fill(h: &Handle, want: &PicFill) -> Result<()> {
    pictures(h, "picture fill")?;
    let read = read_blip_fill(h, 0);
    let Some(mut cur) = read.get() else {
        let e = err_not_derived();
        gostd::bail!(wrap e; "{e}: {}", read.reason());
    };
    for r in [want.crop, want.fill_rect].into_iter().flatten() {
        for (side, v) in pptx_derive::RECT_SIDES.into_iter().zip(r) {
            edit::check_attr("a:CT_RelativeRect", side, &v.to_string())
                .map_err(|err| gostd::errorf!(wrap err; "{side}: {err}"))?;
        }
    }
    match want.fit.as_str() {
        fit if fit == cur.fit => {}
        "" => gostd::bail!("fit: cannot unset the fill mode ({})", cur.fit),
        "tile" => {
            let e = err_read_only();
            gostd::bail!(wrap e; "fit: {e}: a tiled fill's offset, scale, alignment and flip are not modelled; tile is writable back unchanged only");
        }
        "stretch" => {
            h.ensure(&PATH_BLIP_FILL, &edit::a("stretch"))?;
            cur.fill_rect = None; // a new, empty stretch
        }
        fit => gostd::bail!("fit {}: want stretch or tile", q(fit)),
    }
    if want.fill_rect.is_some() && want.fit != "stretch" {
        gostd::bail!("fillRect: the fill rectangle belongs to a stretch fill; give fit stretch");
    }
    write_rel_rect(
        h,
        &PATH_BLIP_FILL,
        &edit::a("srcRect"),
        &PATH_SRC_RECT,
        cur.crop,
        want.crop,
    )
    .map_err(|err| gostd::errorf!(wrap err; "crop: {err}"))?;
    if want.fit == "stretch" {
        write_rel_rect(
            h,
            &PATH_STRETCH,
            &edit::a("fillRect"),
            &PATH_FILL_RECT,
            cur.fill_rect,
            want.fill_rect,
        )
        .map_err(|err| gostd::errorf!(wrap err; "fillRect: {err}"))?;
    }
    Ok(())
}

/// writeRelRect makes the CT_RelativeRect child of parent (at path) hold
/// want: removed when want is nil, ensured otherwise, with each side
/// written only where it differs from cur.
pub(crate) fn write_rel_rect(
    h: &Handle,
    parent: &edit::Path,
    child: &edit::Name,
    path: &edit::Path,
    cur: Option<[i64; 4]>,
    want: Option<[i64; 4]>,
) -> Result<()> {
    let Some(want) = want else {
        return if cur.is_none() {
            Ok(())
        } else {
            h.remove(path)
        };
    };
    if cur.is_none() {
        h.ensure(parent, child)?;
    }
    let cur = cur.unwrap_or_default();
    for (k, side) in pptx_derive::RECT_SIDES.into_iter().enumerate() {
        if cur[k] == want[k] {
            continue;
        }
        if want[k] == 0 {
            h.remove_attr(path, side)?;
        } else {
            h.set_attr(path, side, &want[k].to_string())?;
        }
    }
    Ok(())
}

/// Locks returns the codec of a picture's locks: the a:picLocks flags that
/// are set, sorted by name. A write sets a flag wanted on to "1" (adding
/// a:picLocks when there is none) and removes a flag wanted off (false is
/// the schema default); flags whose value is wanted stay as written.
pub fn locks() -> Codec<Vec<String>> {
    Codec {
        name: "locks".into(),
        read: Rc::new(|h: &Handle, i| {
            if let Some(reason) = not_picture(h, i) {
                return pptx_derive::missing(&reason);
            }
            match pptx_derive::read_pic_locks(h.find_in(i, &PATH_C_NV_PIC_PR)) {
                Ok(m) => pptx_derive::got(&pptx_derive::true_locks(&m), pptx_derive::FROM_SLIDE),
                Err(err) => pptx_derive::missing(&err.to_string()),
            }
        }),
        write: Rc::new(|h: &Handle, want: &Vec<String>| write_locks(h, want)),
        show: Rc::new(|v: &Vec<String>| v.join(" ")),
    }
}

/// writeLocks writes the wanted set of picture lock flags.
pub(crate) fn write_locks(h: &Handle, want: &[String]) -> Result<()> {
    pictures(h, "picture locks")?;
    let nd = err_not_derived();
    if h.find_in(0, &PATH_C_NV_PIC_PR).is_none() {
        gostd::bail!(wrap nd; "{nd}: no p:cNvPicPr");
    }
    let cur = pptx_derive::read_pic_locks(h.find_in(0, &PATH_C_NV_PIC_PR))
        .map_err(|err| gostd::errorf!(wrap nd; "{nd}: {err}"))?;
    let mut on = BTreeMap::new();
    for n in want {
        if edit::attr_type("a:CT_PictureLocking", n).is_none() {
            gostd::bail!("locks: {} is not an a:picLocks flag", q(n));
        }
        on.insert(n.clone(), true);
    }
    // Sorted: attributes are added in name order.
    for n in pptx_derive::true_locks(&on) {
        if !cur.get(&n).is_some_and(|v| *v) {
            h.ensure(&PATH_C_NV_PIC_PR, &edit::a("picLocks"))?;
            h.set_attr(&PATH_PIC_LOCKS, &n, "1")?;
        }
    }
    for (n, v) in &cur {
        if *v && !on.contains_key(n) {
            h.remove_attr(&PATH_PIC_LOCKS, n)?;
        }
    }
    Ok(())
}
