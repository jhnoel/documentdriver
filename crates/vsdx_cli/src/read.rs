use gostd::fmt::q;
use gostd::{Error, Result};
use std::io::{BufWriter, Write};

/// The keys of what read prints.
const READ_RESULTS: &[cli::ResultForm] = &[
    cli::ResultForm {
        of: "without --page or --master",
        shared: &[cli::BASE, cli::NOTES],
        keys: &[
            cli::key("units", "the unit of lengths"),
            cli::key(
                "hazards",
                "what is wrong with it, each {\"kind\", \"at\", \"detail\"}",
            ),
            cli::key(
                "pages",
                "the pages in stored order, each {\"id\", \"name\", \"size\", \"orientation\", \"objects\"}",
            ),
            cli::key("masters", "the masters, as object.add takes them"),
            cli::key(
                "properties",
                "title, author and the other document properties",
            ),
        ],
    },
    cli::ResultForm {
        of: "with --page or --master",
        shared: &[cli::BASE, cli::NOTES],
        keys: &[
            cli::key("page", "the page or master"),
            cli::key("name", "its name"),
            cli::key("units", "the unit of lengths"),
            cli::maybe("size", "[width, height]"),
            cli::maybe("orientation", "portrait or landscape, by its size"),
            cli::maybe("print_orientation", "portrait or landscape, as it prints"),
            cli::maybe("background", "true for a background page"),
            cli::maybe("background_page", "the page shown behind it"),
            cli::key("layers", "the layers, as page.set takes them"),
            cli::key(
                "objects",
                "the objects, first at the bottom, in the form object.add and object.set take",
            ),
            cli::key("connections", "what the connectors are glued to"),
            cli::key(
                "hazards",
                "what may surprise its reader, each {\"kind\", \"at\", \"detail\"}",
            ),
        ],
    },
];

/// readCommand is the grammar and help of vsdx read.
pub(crate) fn read_command() -> cli::Command {
    let help = [
        r#"Without --page or --master, lists the pages in stored order (ID, name,
background, size, orientation, object count) and the masters. With
--page, prints the page's objects in paint order (first is bottom) with
their effective values after master and style inheritance, the glue
between them (connections), its layers and hazards. Lengths are points
on a page whose origin is the top-left corner, y down, unless --units
in; on a page with a drawing scale they are shown as stored, with a
note. Every result starts with base, the file's hash, and has notes.
Legacy .vsd, .vdx and .vsx files are refused. A page or master that
cannot be read is a note in the list, and unreadable_target when it is
asked for.

The list: pages, each {id, name, background, background_page, size,
orientation, print_orientation, objects}; masters, each {id, name,
name_u, hidden, objects}; properties; hazards (stale_values, when Visio
is to recalculate the drawing). orientation is left out for a
square page; print_orientation is the printer's and may differ. A
stencil has masters and no pages. A second page or shape that has the ID
of another is page0~2, page0/s5~2; a background_page that is not there is
#7.

A page: page, name, units, size, orientation, layers, objects,
connections, hazards. An object has
  id, kind (shape, connector, group, picture, other), type (of other),
  name, name_u, master, parent, hidden
  box, rot, flip_h, flip_v; geom, closed, points, paths
  from, to, from_glue, to_glue, from_side, to_side: a connector's ends,
    what each is glued to and on which side; glued: its other glue
  fill, line, shadow, text_block, html, text
  image, media {type, bytes, sha256, px}, crop: a picture's
  props [{id, label, type, value, format, unit, hidden, linked}],
  hyperlinks, layers
  omitted: what could not be derived, each {prop, reason}
Each is there only when it has something to say, in the form a plan
takes it (help object.set). from_glue also shows glue a plan cannot
write: s12@Geometry1.X2, and #12 for a shape that is not there. Objects
of a background page are shown with that page only. --detail sites adds
sites; --detail full adds origins (each value local, inherited, master,
style or theme), z, and cells {n, v, u, f}, the stored ones.

With --format svg (and --page or --master) it writes the page as a
self-contained SVG in points instead (the drawing view, the one render
rasterises without LibreOffice): each object a <g id="page0/s5"> with
data-kind, drawn from the same effective values (master, style and
theme inheritance; the values Visio last cached) over the page's
background pages. Everything is plain paths, solid strokes, text and
embedded data-URI images: dashes are short segments, arrowheads filled
paths and pattern fills explicit hatch lines or dots clipped to the
shape, because rasterisers such as MuPDF (PyMuPDF) ignore dash arrays,
markers, clipping and SVG patterns. The root's data-notes lists what
was left out or approximated, as read's notes do. Text is wrapped with
estimated widths (Carlito, Liberation Sans and Liberation Serif
metrics, matching Calibri, Arial and Times New Roman), so a line may
break a word early or late in another viewer. --ids and --region keep
objects as they do for JSON; --detail and --units are refused. The
marks of an object carry data-role: fill, pattern-bg, pattern, line,
arrowhead (with data-arrow), text, picture or shadow; the root has
data-base, data-page and data-units. Objects on a hidden layer are not
drawn, and the colours of layers are not applied.

The drawing's limits:
"#,
        &limits_help(),
    ]
    .concat();
    cli::Command {
        name: "read".into(),
        args: vec!["drawing.vsdx".into()],
        place: Some(cli::Place {
            name: "pageN|masterN",
            flags: &["page", "master"],
            flag: |arg| {
                if arg.starts_with("master") {
                    "master"
                } else {
                    "page"
                }
            },
        }),
        flags: vec![
            cli::Flag {
                name: "page".into(),
                value: "pageN".into(),
                help: "show this page's objects (page0: the page's stored ID)".into(),
                ..Default::default()
            },
            cli::Flag {
                name: "master".into(),
                value: "masterN".into(),
                help: "show this master's objects (read only)".into(),
                ..Default::default()
            },
            cli::format_flag(&["json", "svg"], "json (default), or svg: the page drawn"),
            cli::Flag {
                name: "detail".into(),
                value: "sites|full".into(),
                enum_: vec!["sites".into(), "full".into()],
                help: "add connection sites ({n, at, side}; glue is s12:n), or origins and stored cells".into(),
                ..Default::default()
            },
            cli::Flag {
                name: "ids".into(),
                value: "ids".into(),
                help: "only these objects and their descendants (page0/s12,page0/s13)".into(),
                ..Default::default()
            },
            cli::Flag {
                name: "region".into(),
                value: "x,y,w,h".into(),
                help: "only objects whose box intersects this one".into(),
                ..Default::default()
            },
            cli::Flag {
                name: "units".into(),
                value: "pt|in".into(),
                enum_: vec!["pt".into(), "in".into()],
                help: "units of lengths (default pt)".into(),
                ..Default::default()
            },
        ],
        json: true,
        results: READ_RESULTS,
        summary: "list the pages and masters, or show one page's objects".into(),
        help,
        ..Default::default()
    }
}

/// limitsHelp returns the drawing view's limits (view.Limits) as help
/// lines.
pub(crate) fn limits_help() -> String {
    vsdx_view::LIMITS
        .iter()
        .map(|l| format!("  - {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The error of a drawing the read layer cannot read.
pub(crate) fn invalid_document(err: Error) -> Error {
    cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err)
}

/// readInput reads the drawing the caller named, once, and opens it
/// as a package so a file that is not a zip (or trips a package
/// limit) is reported in pptx read's form, opc: <path>: <cause> (the
/// path the caller named), as invalid_document, before the bytes are
/// handed to the read layer (which opens them in memory and would
/// name "(in memory)"). Chunk NW.
pub(crate) fn read_input(path: &str) -> Result<Vec<u8>> {
    let data = gostd::os::read_file(path)
        .map_err(|err| cli::err!(cli::CODE_IO, "", "read the drawing: {err}"))?;
    let pkg = opc::open(path).map_err(invalid_document)?;
    pkg.close()
        .map_err(|err| cli::err!(cli::CODE_IO, "", "close the drawing: {err}"))?;
    Ok(data)
}

/// Gives err, the error of a command line that names no page, a hint that
/// lists those of the file, when it can be read.
pub(crate) fn pages_hint(file: &str, err: cli::Error) -> Error {
    let input = read_input(file).ok();
    match input.and_then(|input| vsdx_read::exist(&input, vsdx_vsd::KIND_PAGE)) {
        Some(have) => err.with_hint(have).into(),
        None => err.into(),
    }
}

/// checkPageValue reports a usage error at flag when value is not
/// an address of kind want, with the pages or masters of file as the hint,
/// or the form read lists when file cannot be read. A well-formed address of that kind that the drawing lacks
/// stays not_found downstream.
pub(crate) fn check_page_value(
    file: &str,
    value: &str,
    flag: &str,
    want: vsdx_vsd::Kind,
) -> Result<()> {
    if vsdx_vsd::parse(value).is_ok_and(|a| a.kind == want) {
        return Ok(());
    }
    let hint = if want == vsdx_vsd::KIND_MASTER {
        "a master is master<id>"
    } else {
        "a page is page<id>"
    };
    let have = read_input(file)
        .ok()
        .and_then(|input| vsdx_read::exist(&input, want));
    let name = gostd::strings::trim_prefix(flag, "--");
    Err(cli::err!(
        cli::CODE_USAGE,
        flag,
        "{} is not a {name} address",
        q(value)
    )
    .with_hint(have.map_or(hint.into(), |have| format!("{hint}; {have}")))
    .into())
}

/// runRead is the read handler (chunk C1): the file read once, cli.Hash
/// for base, read.Document or read.WritePage; --page and --master exclusive
/// (usage); the per-page flags only with one of them (usage, as pptx);
/// --region parsed as pptx parses it; errors mapped as pptx's openDeck
/// and readSlide map them.
pub(crate) fn run_read(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let usage =
        |flag: &str, message: String| Err(cli::Error::new(cli::CODE_USAGE, flag, message).into());
    let paged = p.has("page") || p.has("master");
    if p.has("page") && p.has("master") {
        return usage("--master", "--page and --master are exclusive".to_string());
    }
    if p.has("page") {
        check_page_value(&p.args[0], p.get("page"), "--page", vsdx_vsd::KIND_PAGE)?;
    }
    if p.has("master") {
        check_page_value(
            &p.args[0],
            p.get("master"),
            "--master",
            vsdx_vsd::KIND_MASTER,
        )?;
    }
    let svg = p.get("format") == "svg";
    if svg && let Some(f) = ["detail", "units"].into_iter().find(|f| p.has(f)) {
        return usage(
            &format!("--{f}"),
            format!("--{f} does not go with --format svg"),
        );
    }
    if !paged {
        if svg {
            let message = "--format svg goes with --page or --master";
            let err = cli::Error::new(cli::CODE_USAGE, "--format", message);
            return Err(pages_hint(&p.args[0], err));
        }
        if let Some(f) = ["detail", "ids", "region", "units"]
            .into_iter()
            .find(|f| p.has(f))
        {
            let message = format!("--{f} goes with --page or --master");
            let err = cli::Error::new(cli::CODE_USAGE, &format!("--{f}"), message);
            return Err(pages_hint(&p.args[0], err));
        }
    }
    let mut region = None;
    if p.has("region") {
        region = Some(
            cli::parse_region(p.get("region"))
                .map_err(|err| cli::wrap(cli::CODE_USAGE, "--region", err))?,
        );
    }
    let ids = p
        .get("ids")
        .split(',')
        .map(gostd::strings::trim_space)
        .filter(|id| !id.is_empty());
    let ids: Vec<String> = ids.map(str::to_string).collect();
    let input = read_input(&p.args[0])?;
    let base = cli::hash(&input);
    if !paged {
        let sum = vsdx_read::document(&input, &base).map_err(invalid_document)?;
        return p.write_result(stdout, &cli::marshal(&sum)?);
    }
    let address = if p.has("master") {
        p.get("master")
    } else {
        p.get("page")
    };
    let opts = vsdx_read::Options {
        units: p.get("units").to_string(),
        detail: p.get("detail").to_string(),
        ids,
        region,
        ..Default::default()
    };
    if svg {
        return buffered(stdout, &mut |w| {
            vsdx_read::write_page_svg(w, &input, &base, address, &opts)
        });
    }
    // Without --pretty the page streams to stdout through a buffered
    // writer (chunk RM3); with it the buffered path keeps the bytes
    // cli::write_json indents exactly as before.
    if !p.has("pretty") {
        return buffered(&mut p.result(stdout), &mut |w| {
            vsdx_read::write_page(w, &input, &base, address, &opts)
        });
    }
    let mut buf = Vec::new();
    vsdx_read::write_page(&mut buf, &input, &base, address, &opts).map_err(invalid_document)?;
    p.write_result(stdout, &buf)
}

/// Runs page on a buffered writer to stdout. What is still in the buffer
/// when it fails is not written.
fn buffered(
    stdout: &mut dyn Write,
    page: &mut dyn FnMut(&mut dyn Write) -> Result<()>,
) -> Result<()> {
    let mut bw = BufWriter::with_capacity(4096, stdout);
    if let Err(err) = page(&mut bw) {
        drop(bw.into_parts());
        return Err(invalid_document(err));
    }
    if let Err(err) = bw.flush() {
        drop(bw.into_parts());
        return Err(cli::err!(
            cli::CODE_IO,
            "",
            "write the result: {}",
            gostd::errors::io_text(&err)
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value of another kind is a usage error at the flag.
    #[test]
    fn page_values() {
        assert!(check_page_value("", "page0~2", "--page", vsdx_vsd::KIND_PAGE).is_ok());
        for v in ["master1", "page0/s1", "x", ""] {
            let e = check_page_value("", v, "--page", vsdx_vsd::KIND_PAGE)
                .unwrap_err()
                .with_as(cli::Error::clone)
                .unwrap();
            assert_eq!(
                (e.path.as_str(), e.message),
                ("--page", format!("{} is not a page address", q(v)))
            );
        }
    }
}
