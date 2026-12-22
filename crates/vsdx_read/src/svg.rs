use crate::*;
use gostd::Result;
use gostd::fmt::q;
use std::collections::HashSet;
use std::io::{self, Write};
use std::rc::Rc;

/// maxBackgroundDepth bounds the chain of background pages drawn under
/// a page; a longer chain, or a cycle, stops with a note.
pub(crate) const MAX_BACKGROUND_DEPTH: i64 = 8;

/// maxPictureBytes bounds the bytes of one picture the drawing view
/// embeds; a larger picture is left out with a note.
pub(crate) const MAX_PICTURE_BYTES: usize = 64 << 20;

/// PageScene builds the drawing view of one page (or master) of input:
/// its objects, kept by o.IDs and o.Region as read keeps them, drawn
/// from the read model (built with model.Options.Draw) over the
/// objects of its background pages, and the notes on what the drawing
/// leaves out or approximates. Errors are Page's: not_found for an
/// unknown address, unreadable_target for a page that cannot be read.
pub fn page_scene(
    input: &[u8],
    base: &str,
    address: &str,
    o: &Options,
) -> Result<(render::Scene, Vec<Note>)> {
    let a = vsdx_vsd::parse(address)
        .map_err(|err| cli::Error::new(cli::CODE_NOT_FOUND, "", err.to_string()))?;
    if a.kind != vsdx_vsd::KIND_PAGE && a.kind != vsdx_vsd::KIND_MASTER {
        return Err(cli::err!(
            cli::CODE_NOT_FOUND,
            "",
            "no page {} in the drawing's page list",
            q(address)
        )
        .into());
    }
    let (pkg, d, r) = open_doc(input)?;
    let mo = vsdx_model::Options {
        draw: true,
        ..Default::default()
    };
    let p = build_container(&d, &r, &a, &mo, address, || {
        cli::err!(
            cli::CODE_NOT_FOUND,
            "--page",
            "no page {address}: not found"
        )
    })?;
    if !p.has_size.get() {
        return Err(cli::err!(
            cli::CODE_UNREADABLE_TARGET,
            "--page",
            "the page has no size to draw"
        )
        .into());
    }
    let kept = select_objects(&p, o);
    p.objects.replace(kept);
    let vo = vsdx_view::Options {
        media: Some(media_reader(&pkg)),
    };
    let backs = backgrounds(&d, &r, &p);
    let (mut scene, notes) = vsdx_view::build(&p, &vo);
    let mut all = Vec::new();
    // Background pages are drawn first, bottom-most first; their
    // notes come before the page's own.
    let mut under = Vec::new();
    for v in backs.pages.iter().rev() {
        let (bs, bn) = vsdx_view::build(v, &vo);
        under.extend(bs.groups);
        all.extend(bn);
    }
    all.extend(backs.notes);
    all.extend(notes);
    scene.groups.splice(0..0, under);
    let out: Vec<Note> = all.into_iter().map(Note::from).collect();
    let j = cli::marshal(&out)?;
    let id = p.id.borrow().clone();
    let attrs = [
        ["data-base", base],
        ["data-page", &id],
        ["data-units", "pt"],
        ["data-notes", &String::from_utf8_lossy(&j)],
    ]
    .map(|a| a.map(String::from));
    scene.attrs = attrs.into();
    Ok((scene, out))
}

/// backgroundSet is the background pages under a page, nearest first,
/// and the notes on the chain.
#[derive(Clone, Default)]
pub(crate) struct BackgroundSet {
    pub(crate) pages: Vec<Rc<vsdx_model::Page>>,
    pub(crate) notes: Vec<vsdx_doc::Note>,
}

/// backgrounds builds the chain of background pages under p (its
/// BackPage, that page's, and so on), each with all its objects.
pub(crate) fn backgrounds(
    d: &Rc<vsdx_doc::Document>,
    r: &Rc<vsdx_inherit::Resolver>,
    p: &vsdx_model::Page,
) -> BackgroundSet {
    let mut out = BackgroundSet::default();
    let id = p.id.borrow().clone();
    let mut seen = HashSet::from([id.clone()]);
    let mut next = p.back_page.borrow().clone();
    let mut depth = 0;
    while !next.is_empty() {
        let mut stop = |at: &str, reason: String| {
            out.notes.push(vsdx_doc::Note {
                at: at.into(),
                reason,
            })
        };
        if seen.contains(&next) || depth == MAX_BACKGROUND_DEPTH {
            stop(
                &id,
                format!("background page chain stops at {next} (a cycle or longer than 8)"),
            );
            break;
        }
        seen.insert(next.clone());
        let a = match vsdx_vsd::parse(&next) {
            Ok(a) if a.kind == vsdx_vsd::KIND_PAGE => a,
            _ => {
                stop(&id, format!("background page {next} not drawn"));
                break;
            }
        };
        let Some(e) = page_entry(d, a.container, a.page_dup) else {
            stop(&id, format!("background page {next} not found"));
            break;
        };
        let mo = vsdx_model::Options {
            draw: true,
            ..Default::default()
        };
        let bp = match vsdx_model::build_page(Some(d), r, Some(&e), &mo) {
            Ok(bp) => bp,
            Err(err) => {
                stop(&next, format!("background page cannot be read: {err}"));
                break;
            }
        };
        next = bp.back_page.borrow().clone();
        out.pages.push(bp);
        depth += 1;
    }
    out
}

/// mediaReader returns a view.Media reading parts of pkg, at most
/// maxPictureBytes each.
pub(crate) fn media_reader(pkg: &Rc<opc::Package>) -> vsdx_view::Media {
    let pkg = pkg.clone();
    Rc::new(move |part| {
        if !pkg.has(part) {
            return None;
        }
        let pt = pkg.part(part).ok()?;
        let typ = pt.content_type().unwrap_or_default();
        let mut lw = LimitWriter {
            b: Vec::new(),
            max: MAX_PICTURE_BYTES,
        };
        pt.write_to(&mut lw).ok()?;
        Some((lw.b, typ))
    })
}

/// limitWriter keeps the bytes written to it in b, at most max.
pub(crate) struct LimitWriter {
    pub(crate) b: Vec<u8>,
    pub(crate) max: usize,
}

impl Write for LimitWriter {
    /// Write keeps b while it fits and fails once it does not.
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if b.len() > self.max.saturating_sub(self.b.len()) {
            return Err(io::ErrorKind::WriteZero.into());
        }
        self.b.extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// WritePageSVG writes the drawing view of one page (PageScene) to w as
/// a self-contained SVG in points.
pub fn write_page_svg(
    w: &mut dyn Write,
    input: &[u8],
    base: &str,
    address: &str,
    o: &Options,
) -> Result<()> {
    let (scene, _) = page_scene(input, base, address, o)?;
    render::write_svg(w, &scene)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A write that does not fit is refused whole.
    #[test]
    fn limit_writer() {
        let mut lw = LimitWriter {
            b: Vec::new(),
            max: 4,
        };
        assert!(lw.write_all(b"abc").is_ok());
        assert!(lw.write_all(b"de").is_err());
        assert!(lw.write_all(b"d").is_ok());
        assert_eq!(lw.b, b"abcd");
    }
}
