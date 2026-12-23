use crate::*;
use gostd::fmt::q;
use gostd::{Error, Result};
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
    let a = vsdx_vsd::parse(address)
        .map_err(|err| cli::Error::new(cli::CODE_NOT_FOUND, "", err.to_string()))?;
    let no_page = |path: &str| {
        cli::err!(
            cli::CODE_NOT_FOUND,
            path,
            "no page {} in the drawing's page list",
            q(address)
        )
    };
    if a.kind != vsdx_vsd::KIND_PAGE && a.kind != vsdx_vsd::KIND_MASTER {
        return Err(no_page("").into());
    }
    let (_, d, r) = open_doc(input)?;
    let p = build_container(&d, &r, &a, &mo, address, || no_page("--page"))?;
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
        let color = (!l.color.is_empty()).then(|| {
            let mut c = LayerColorJSON {
                hex: l.color.clone(),
                ..LayerColorJSON::default()
            };
            if l.has_transparency && l.transparency != 0.0 {
                c.transparency = geom::format_num(l.transparency).into();
            }
            c
        });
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
            connector: c.connector,
            from: c.from,
            to: c.to,
            from_glue: c.from_glue,
            to_glue: c.to_glue,
        });
    }
    for h in p.hazards.take() {
        tail.hazards.push(HazardJSON {
            kind: h.kind,
            id: h.id,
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
