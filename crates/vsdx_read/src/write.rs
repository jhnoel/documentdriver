use crate::*;
use gostd::fmt::q;
use gostd::{Error, Result};
use std::collections::HashSet;
use std::io::Write;
use std::rc::Rc;

/// WritePage reads one page (or master, for an address master<N>) of
/// input and streams its JSON result to w in the layout Page uses:
/// base, page, name, units, size, orientation, background,
/// background_page, layers, objects, connections, hazards, notes, and
/// a trailing newline. The head, each object and the tail are each
/// marshalled once, through one reused cli.ObjectEncoder, so no
/// output buffer is held and no object is marshalled twice (chunk
/// RM3). An error before output starts keeps its code (not_found,
/// unreadable_target); a marshal or write failure after the page is
/// built is reported as io, as cli.WriteJSON reports it, because
/// every value is a plain Go value and no marshal can fail for one.
pub fn write_page<'a>(
    w: &mut dyn Write,
    input: impl Into<Input<'a>>,
    base: &str,
    address: &str,
    o: &Options,
) -> Result<()> {
    let a = container_addr(address)?;
    open_pages(input)?.write(w, &a, base, address, o)
}

/// The error of an address that names no page, at path.
fn no_page(address: &str, path: &str) -> cli::Error {
    cli::err!(
        cli::CODE_NOT_FOUND,
        path,
        "no page {} in the drawing's page list",
        q(address)
    )
}

/// containerAddr parses address, which must name a page or a master.
fn container_addr(address: &str) -> Result<vsdx_vsd::Address> {
    let a = vsdx_vsd::parse(address)
        .map_err(|err| cli::Error::new(cli::CODE_NOT_FOUND, "", err.to_string()))?;
    if a.kind != vsdx_vsd::KIND_PAGE && a.kind != vsdx_vsd::KIND_MASTER {
        return Err(no_page(address, "").into());
    }
    Ok(a)
}

/// How many bytes Pages reads before it opens the drawing again to let go of
/// what it holds.
const KEEP_READ: i64 = 64 << 20;

/// Pages reads pages of a drawing opened once. The masters and styles a
/// page uses are kept for the pages after it. The drawing is opened again
/// after each keep bytes read, so that many pages do not hold more than the
/// read limits let one page hold, and keep.
pub struct Pages<'a> {
    input: Input<'a>,
    pub keep: i64,
    /// The bytes read since the drawing was opened.
    pub read: i64,
    drawing: Opened,
}

/// A drawing open for reading.
struct Opened {
    pkg: Rc<opc::Package>,
    d: Rc<vsdx_doc::Document>,
    r: Rc<vsdx_inherit::Resolver>,
    /// The bytes read when the drawing was opened: each page has the read
    /// limits of a drawing just opened.
    mark: opc::Reads,
}

/// open opens the drawing input.
fn open(input: Input) -> Result<Opened> {
    let (pkg, d, r) = open_doc(input)?;
    let mark = pkg.mark_reads();
    Ok(Opened { pkg, d, r, mark })
}

/// OpenPages opens the drawing input, as Page does.
pub fn open_pages<'a>(input: impl Into<Input<'a>>) -> Result<Pages<'a>> {
    let input = input.into();
    Ok(Pages {
        input,
        keep: KEEP_READ,
        read: 0,
        drawing: open(input)?,
    })
}

impl Pages<'_> {
    /// Page reads one page (or master) as Page does. A note on a master or
    /// a style is in every result from the first page that uses it on.
    pub fn page(&mut self, base: &str, address: &str, o: &Options) -> Result<Vec<u8>> {
        let a = container_addr(address)?;
        let mut buf = Vec::new();
        self.write(&mut buf, &a, base, address, o)?;
        Ok(buf)
    }

    /// renew gives the next page the read limits of a drawing just opened,
    /// and opens the drawing again after keep bytes.
    fn renew(&mut self) -> Result<()> {
        self.read += self.drawing.pkg.reset_reads(self.drawing.mark);
        if self.read > self.keep {
            self.drawing = open(self.input)?;
            self.read = 0;
        }
        Ok(())
    }

    /// changed_hazards are the hazards of the objects among ids on the page at
    /// address, whose size changed when resized, that read does not show: the kind, the address, the reason and
    /// the numbers in words. off_page is an object that crosses the page's
    /// edge, whether or not it is among ids on a resized page, text_overflow one, but a connector, whose text box cannot hold
    /// its text (overflow). A page that is not there or cannot be read has
    /// none.
    pub fn changed_hazards(
        &mut self,
        address: &str,
        ids: &HashSet<&str>,
        resized: bool,
    ) -> Result<Vec<(&'static str, String, &'static str, String)>> {
        self.renew()?;
        let (d, r) = (&self.drawing.d, &self.drawing.r);
        let Ok(a) = vsdx_vsd::parse(address) else {
            return Ok(Vec::new());
        };
        let e = page_entry(d, a.container, a.page_dup);
        let o = vsdx_model::Options {
            draw: !ids.is_empty(),
            release_nodes: true,
            ..Default::default()
        };
        let Ok(p) = vsdx_model::build_page(Some(d), r, e.as_deref(), &o) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for o in p.objects.borrow().iter() {
            let changed = ids.contains(o.id.as_str());
            if !changed && !resized {
                continue;
            }
            if let Some((reason @ "crosses_edge", detail)) = p.beyond_edge(o) {
                out.push(("off_page", o.id.clone(), reason, detail));
            }
            if !changed || o.kind == vsdx_model::CONNECTOR {
                continue;
            }
            let drawing = o.draw.borrow().clone();
            let text = drawing.and_then(|d| d.text.borrow().clone());
            if let Some((reason, detail)) = text.and_then(|text| overflow(&text)) {
                out.push(("text_overflow", o.id.clone(), reason, detail));
            }
        }
        Ok(out)
    }

    /// write streams the page or master a, parsed from address, to w.
    fn write(
        &mut self,
        w: &mut dyn Write,
        a: &vsdx_vsd::Address,
        base: &str,
        address: &str,
        o: &Options,
    ) -> Result<()> {
        self.renew()?;
        let (d, r) = (&self.drawing.d, &self.drawing.r);
        let in_ = o.units == "in";
        let full = o.detail == "full";
        // The nodes are released: nothing here needs them once the page is
        // built.
        let mo = vsdx_model::Options {
            sites: o.detail == "sites" || full,
            full,
            release_nodes: true,
            checkpoint: o.checkpoint.clone(),
            ..Default::default()
        };
        let p = build_container(d, r, a, &mo, address, || no_page(address, "--page"))?;
        check_ids(&p, address, &o.ids)?;
        let mut head = PageHeadJSON {
            base: base.into(),
            page: p.id.borrow().clone(),
            name: p.name.borrow().clone(),
            units: if in_ { "in" } else { "pt" }.into(),
            orientation: p.orientation.borrow().clone(),
            print_orientation: p.print_orientation.borrow().clone(),
            background: p.background.get(),
            background_page: p.back_page.borrow().clone(),
            ..PageHeadJSON::default()
        };
        if p.has_size.get() {
            head.size = [p.w.get(), p.h.get()]
                .map(|v| vsdx_vsd::show_inches(v, in_).into())
                .into();
        }
        let layers = p.layers.borrow().clone();
        for l in layers {
            let transparency = if l.has_transparency {
                l.transparency
            } else {
                0.0
            };
            let color = (!l.color.is_empty()).then(|| clear_color(&l.color, transparency));
            head.layers.push(LayerJSON {
                id: l.id,
                name: l.name,
                index: l.index,
                visible: l.visible,
                print: l.print,
                lock: l.lock,
                color,
            });
        }
        let mut tail = PageTailJSON::default();
        for c in p.connections.take() {
            tail.connections.push(ConnectionJSON {
                id: c.connector,
                from: c.from,
                to: c.to,
                from_glue: c.from_glue,
                to_glue: c.to_glue,
            });
        }
        for h in p.hazards.take() {
            tail.hazards.push(HazardJSON {
                kind: h.kind,
                at: h.at,
                reason: h.reason,
                detail: h.detail,
            });
        }
        let doc_notes = d.notes.borrow().clone();
        tail.notes.extend(
            doc_notes
                .into_iter()
                .chain(p.notes.take())
                .chain(r.notes())
                .map(Note::from),
        );
        write_page_json(w, &head, &tail, &select_objects(&p, o), in_, full)
    }
}

/// writePageJSON streams a built page result to w: the marshalled head
/// (without its closing brace), then the objects one by one, then the
/// marshalled tail (without its opening brace), through one reused
/// cli.ObjectEncoder, each value marshalled once. A marshal or write
/// failure is io, as cli.WriteJSON reports one.
pub(crate) fn write_page_json(
    w: &mut dyn Write,
    head: &PageHeadJSON,
    tail: &PageTailJSON,
    objects: &[Rc<vsdx_model::Object>],
    in_: bool,
    full: bool,
) -> Result<()> {
    stream_page(w, head, tail, objects, in_, full)
        .map_err(|err: Error| cli::err!(cli::CODE_IO, "", "write the result: {err}").into())
}

/// streamPage is writePageJSON with the errors of the marshalling and
/// the writer as they are.
fn stream_page(
    w: &mut dyn Write,
    head: &PageHeadJSON,
    tail: &PageTailJSON,
    objects: &[Rc<vsdx_model::Object>],
    in_: bool,
    full: bool,
) -> Result<()> {
    let mut enc = cli::ObjectEncoder::new(w);
    let b = enc.encode_buffered(head)?;
    enc.write(b.strip_suffix(b"}").unwrap_or(&b))?;
    enc.write_string(",\"objects\":[")?;
    for (i, obj) in objects.iter().enumerate() {
        if i > 0 {
            enc.write_string(",")?;
        }
        enc.encode(&object_json_of(obj, in_, full))?;
    }
    enc.write_string("],")?;
    let b = enc.encode_buffered(tail)?;
    enc.write(b.strip_prefix(b"{").unwrap_or(&b))?;
    enc.write_string("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pieces join into one object, its lists empty rather than null.
    #[test]
    fn joined() {
        let head = PageHeadJSON {
            base: "sha256:0".into(),
            page: "page0".into(),
            ..Default::default()
        };
        let objects: Vec<_> = ["page0/s1", "page0/s2"]
            .map(|id| {
                Rc::new(vsdx_model::Object {
                    id: id.into(),
                    kind: "shape".into(),
                    ..Default::default()
                })
            })
            .into();
        let mut out = Vec::new();
        write_page_json(
            &mut out,
            &head,
            &PageTailJSON::default(),
            &objects,
            false,
            false,
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            concat!(
                r#"{"base":"sha256:0","page":"page0","name":"","units":"","layers":[],"#,
                r#""objects":[{"id":"page0/s1","kind":"shape"},{"id":"page0/s2","kind":"shape"}],"#,
                r#""connections":[],"hazards":[],"notes":[]}"#,
                "\n"
            )
        );
    }

    /// A failing writer is an io error.
    #[test]
    fn write_fails() {
        let mut out: &mut [u8] = &mut [0; 4];
        let err = write_page_json(
            &mut out,
            &PageHeadJSON::default(),
            &PageTailJSON::default(),
            &[],
            false,
            false,
        );
        assert!(
            err.unwrap_err()
                .to_string()
                .starts_with("io: write the result: ")
        );
    }
}
