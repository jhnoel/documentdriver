use crate::*;
use gostd::image::RGBA;
use gostd::{Error, Result, errorf};
use std::io::Write;

/// The keys of what render prints.
const RENDER_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &[],
    keys: &[
        cli::key("saved", "the file written"),
        cli::key("px", "[width, height] of the picture, in pixels"),
        cli::key("size", "[width, height] in points: the page's"),
        cli::maybe(
            "region",
            "with --region content: [x, y, width, height] of what the picture shows, in points",
        ),
        cli::key("scale", "pixels for a point"),
        cli::key("hidden", "true when the page is hidden"),
        cli::key("key", "the numbers drawn, each {\"n\", \"id\"}"),
        cli::key("renderer", "libreoffice or svg: what drew it"),
        cli::key(
            "notes",
            "what the picture leaves out or approximates, each {\"at\", \"reason\"}",
        ),
    ],
}];

/// renderCommand is the grammar and help of vsdx render.
pub(crate) fn render_command() -> cli::Command {
    let help = [
        "Rasterises one page to the PNG named by -o (required). Two renderers
draw it, and the result's renderer says which one did:

  libreoffice  headless LibreOffice, as ",
        &cli::spell("pptx", "render"),
        " draws a slide; soffice
               comes from DD_SOFFICE or PATH, with pdftoppm, mutool or gs.
               LibreOffice draws the values the file caches. Measured on
               LibreOffice 26.2: it draws a shape's whole text in the
               formatting of its last run (Visio-written text too), so a
               label with mixed sizes or bold words shows one style; it
               honours text_block box, angle, valign and insets, but
               draws a background only behind the letters (no insets)
               and opaque (no transparency).
  svg          the drawing read --format svg writes, rasterised with
               no other program: the same paths, hatches, dashes, arrowheads
               and pictures, and text drawn with embedded open fonts
               (Carlito, Liberation Sans and Serif: the metrics of Calibri,
               Arial and Times New Roman; DejaVu Sans for characters they
               lack), each run in its face, size, bold and italic. Its
               notes list what it left out or approximated. The fonts and
               their licences: ",
        &cli::spell("vsdx", "help fonts"),
        ".

--renderer auto (the default) uses libreoffice when it is installed (DD_SOFFICE
names a file that exists, or soffice is on PATH or in its usual place, and a
PDF rasteriser is on PATH) and svg otherwise; libreoffice without
LibreOffice is operation_failed and writes nothing. Either picture is for checking, not proof of what Visio draws.
Overlays come from the read model, in the page's coordinates.

The result: saved, px [width, height] in pixels, size [width, height] in
points (the page's), region [x, y, width, height] in points with --region
content, scale, hidden, key [{n, id}] (the number each marked object has in
the picture), renderer, notes [{at, reason}] (what svg left out; always
empty for libreoffice).",
    ]
    .concat();
    cli::Command {
        name: "render".into(),
        args: vec!["drawing.vsdx".into()],
        place: Some(cli::Place {
            name: "pageN",
            flags: &["page"],
            flag: |_| "page",
        }),
        flags: vec![
            cli::Flag { name: "page".into(), value: "pageN".into(), help: "the page (required)".into(), required: true, ..Default::default() },
            cli::required_out_flag(),
            cli::Flag { name: "overlay".into(), value: "ids,sites,glue".into(), help: "marks to draw".into(), ..Default::default() },
            cli::Flag { name: "ids".into(), value: "ids".into(), help: "limit the marks to these objects and their descendants".into(), ..Default::default() },
            cli::Flag { name: "region".into(), value: render::CONTENT.into(), enum_: vec![render::CONTENT.into()], help: render::REGION_HELP.into(), ..Default::default() },
            cli::Flag { name: "scale".into(), value: "n".into(), help: "pixels per point (default 1.5)".into(), ..Default::default() },
            cli::Flag { name: "renderer".into(), value: "auto|libreoffice|svg".into(), enum_: vec!["auto".into(), "libreoffice".into(), "svg".into()], help: "who draws the page: auto (default; LibreOffice when installed, else svg), libreoffice, or svg (the read --format svg drawing, which needs no other program)".into(), ..Default::default() },
        ],
        json: true,
        results: RENDER_RESULTS,
        summary: "rasterise a page to a PNG, with optional overlays".into(),
        help,
        ..Default::default()
    }
}

/// runRender rasterises one page to a PNG and writes the JSON result.
/// The page is located before LibreOffice runs, so an unknown page is
/// not_found and an unreadable page is unreadable_target even without
/// it.
pub(crate) fn run_render(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let (page, out) = (p.get("page"), p.get("out"));
    if page.is_empty() {
        let err = cli::err!(cli::CODE_USAGE, "--page", "render needs --page");
        return Err(pages_hint(&p.args[0], err));
    }
    check_page_value(&p.args[0], page, "--page", vsdx_vsd::KIND_PAGE)?;
    if out.is_empty() {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "--out",
            "render needs -o, the PNG to write"
        )
        .into());
    }
    let mut scale = render::DEFAULT_SCALE;
    if p.has("scale") {
        scale = render::parse_scale(p.get("scale"))
            .map_err(|err| cli::wrap(cli::CODE_USAGE, "--scale", err))?;
    }
    let overlay = render::parse_overlay(p.get("overlay"))
        .map_err(|err| cli::wrap(cli::CODE_USAGE, "--overlay", err))?;
    let input = read_input(&p.args[0])?;
    let info = vsdx_read::locate(&input, page).map_err(operation_failed)?;
    let (mut img, renderer, notes) = draw_page(p, &input, &info, scale)?;
    let mut key = Vec::new();
    if overlay.ids || overlay.sites || overlay.glue {
        let marks = page_marks(&input, &info.page, &id_list(p.get("ids")), overlay.sites)
            .map_err(operation_failed)?;
        key = render::draw(&mut img, info.w, info.h, &marks, overlay);
    }
    let (img, region) = render::crop_region(img, p.get("region"), scale);
    let mut png = Vec::new();
    render::encode_png(&mut png, &img)?;
    opc::write_file(out, &png, 0o644).map_err(|err| cli::wrap(cli::CODE_IO, "--out", err))?;
    let result = render::RenderResult {
        saved: out.to_string(),
        px: [img.bounds().dx(), img.bounds().dy()],
        size: [
            geom::format_num(info.w).into(),
            geom::format_num(info.h).into(),
        ],
        region,
        scale,
        key,
        ..Default::default()
    };
    p.write_result(
        stdout,
        &cli::marshal(&RenderResult {
            result,
            renderer,
            notes,
        })?,
    )
}

/// The error of a page that cannot be drawn.
fn operation_failed(err: Error) -> Error {
    cli::wrap(cli::CODE_OPERATION_FAILED, "", err)
}

/// renderResult is vsdx render's result: pptx render's fields, then
/// the renderer that drew the picture ("libreoffice" or "svg") and the
/// notes on what it left out (always empty for libreoffice, whose
/// omissions are not known).
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub(crate) struct RenderResult {
    #[tag(embed)]
    pub result: render::RenderResult,
    #[tag(json = "renderer")]
    pub renderer: String,
    #[tag(json = "notes")]
    pub notes: Vec<vsdx_read::Note>,
}

/// drawPage draws page info of input with the renderer --renderer
/// selects, returning the picture, the renderer used and its notes.
pub(crate) fn draw_page(
    p: &cli::Parsed,
    input: &[u8],
    info: &vsdx_read::PageInfo,
    scale: f64,
) -> Result<(RGBA, String, Vec<vsdx_read::Note>)> {
    let choice = match p.get("renderer") {
        "" => "auto",
        choice => choice,
    };
    if choice != "svg" {
        let env = gostd::os::text(&std::env::var_os("DD_SOFFICE").unwrap_or_default());
        let mut started = render::new(&env);
        // auto takes LibreOffice only when DD_SOFFICE names a file
        // that exists; libreoffice tries it and reports the failure.
        if let Ok(renderer) = &started
            && choice == "auto"
            && !env.is_empty()
            && !std::fs::metadata(gostd::os::path(&env)).is_ok_and(|m| !m.is_dir())
        {
            renderer.close().map_err(|err| {
                cli::err!(
                    cli::CODE_IO,
                    "",
                    "remove the render's temporary files: {err}"
                )
            })?;
            started = Err(render::err_no_soffice());
        }
        match started {
            Ok(renderer) => {
                let img = render_page(&renderer, &p.args[0], info, scale);
                drop(renderer.close());
                let img = img.map_err(|err| cli::wrap(cli::CODE_OPERATION_FAILED, "-o", err))?;
                return Ok((img, "libreoffice".to_string(), Vec::new()));
            }
            Err(err) if choice == "libreoffice" => return Err(renderer_error(&err).into()),
            Err(_) => {}
        }
    }
    let (scene, mut notes) =
        vsdx_read::page_scene(input, "", &info.page, &vsdx_read::Options::default())
            .map_err(operation_failed)?;
    let (img, rnotes) = render::rasterise(&scene, scale)
        .map_err(|err| cli::wrap(cli::CODE_OPERATION_FAILED, "--scale", err))?;
    for n in rnotes {
        let (at, reason, _) = gostd::strings::cut(&n, ": ");
        notes.push(vsdx_read::Note {
            at: at.to_string(),
            reason: reason.to_string(),
        });
    }
    Ok((img, "svg".to_string(), notes))
}

/// idList splits a comma-separated --ids value into trimmed addresses.
pub(crate) fn id_list(value: &str) -> Vec<String> {
    value
        .split([',', ' '])
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect()
}

/// renderPage converts the drawing at file and rasterises the PDF page
/// info.Index+1 at scale pixels per point, returning only that page's
/// own size: LibreOffice sizes every PDF page to the union of all pages,
/// so the raster of a smaller page is cut to info.W by info.H (see
/// render.CropToPage). It refuses when the PDF page count is known and
/// differs from the drawing's page count.
pub(crate) fn render_page(
    renderer: &render::Renderer,
    file: &str,
    info: &vsdx_read::PageInfo,
    scale: f64,
) -> Result<RGBA> {
    let pdf = renderer.convert(file, "drawing.vsdx", "", render::DEFAULT_TIMEOUT)?;
    let n = render::count_pages(&pdf);
    if n > 0 && n != info.count {
        return Err(errorf!(
            "render: LibreOffice exported {n} pages for a {}-page drawing; cannot map {} to a page",
            info.count,
            info.page
        ));
    }
    let img = renderer.rasterise(&pdf, info.index + 1, 72.0 * scale, render::DEFAULT_TIMEOUT)?;
    Ok(render::crop_to_page(img, info.w, info.h, scale))
}

/// pageMarks reads page of input through read.PageModel and turns its
/// objects into drawing marks in the page's points: a connector by
/// its ends, a shape by its box and rotation, with its sites when
/// sites and a glue end for each glued connector end. An object with
/// no box, path, site or glue end has nothing to mark and is left out.
pub(crate) fn page_marks(
    input: &[u8],
    page: &str,
    ids: &[String],
    sites: bool,
) -> Result<Vec<render::Mark>> {
    let detail = if sites { "sites" } else { "" };
    let opts = vsdx_read::Options {
        detail: detail.to_string(),
        ids: ids.to_vec(),
        ..Default::default()
    };
    let shown = vsdx_read::page_model(input, page, &opts)?;
    let mut marks = Vec::new();
    for o in shown.objects.borrow().iter() {
        let mut mark = render::Mark {
            id: o.id.clone(),
            ..Default::default()
        };
        let (from, to) = (o.from.borrow(), o.to.borrow());
        if let (Some(from), Some(to)) = (&*from, &*to) {
            mark.path = vec![[from.x, from.y], [to.x, to.y]];
        } else if let Some(b) = &*o.box_.borrow() {
            mark.box_ = [b.x, b.y, b.w, b.h];
            mark.rot = b.rot;
        }
        mark.sites = o
            .sites
            .borrow()
            .iter()
            .map(|site| [site.pt.x, site.pt.y])
            .collect();
        mark.site_numbers = o.sites.borrow().iter().map(|site| site.n).collect();
        for (glue, end) in [(&o.from_glue, &from), (&o.to_glue, &to)] {
            if !glue.borrow().is_empty()
                && let Some(end) = &**end
            {
                mark.ends.push([end.x, end.y]);
            }
        }
        if mark.path.is_empty()
            && mark.box_ == [0.0; 4]
            && mark.sites.is_empty()
            && mark.ends.is_empty()
        {
            continue;
        }
        marks.push(mark);
    }
    Ok(marks)
}

/// rendererError is the error of a renderer that cannot start.
/// LibreOffice or a PDF rasteriser that is missing makes render
/// operation_failed at -o (the picture that cannot be made), as xlsx
/// --recalc is at --recalc without LibreOffice.
pub(crate) fn renderer_error(err: &Error) -> cli::Error {
    let hint =
        "install LibreOffice (and pdftoppm, mutool or gs) or set DD_SOFFICE, or use --renderer svg";
    cli::Error {
        cause: Some(err.clone()),
        ..cli::err!(cli::CODE_OPERATION_FAILED, "-o", "{err}").with_hint(hint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Commas and spaces separate, empty ids go.
    #[test]
    fn ids() {
        assert_eq!(id_list("a, b,,c "), ["a", "b", "c"]);
        assert!(id_list("").is_empty());
    }

    /// A render whose picture cannot be written is an io error at --out and
    /// leaves the file that was there, alone in its folder.
    #[test]
    fn a_failed_write_keeps_the_target() {
        let run = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = app("").run(&args, &mut out, &mut err);
            (code, String::from_utf8(err).unwrap())
        };
        let dir = gostd::os::mkdir_temp("render").unwrap();
        let (drawing, folder) = (
            format!("{}/d.vsdx", dir.path()),
            format!("{}/o", dir.path()),
        );
        std::fs::create_dir(&folder).unwrap();
        let out = format!("{folder}/x.png");
        assert_eq!(run(&["create", "--empty", "-o", &drawing]).0, 0);
        std::fs::write(&out, "before").unwrap();
        let restore = opc::set_fault_hook_for(
            &out,
            std::rc::Rc::new(|stage, _| {
                if stage == opc::STAGE_WRITE {
                    return Err(errorf!("no space left"));
                }
                Ok(())
            }),
        );
        let render = [
            "render",
            &drawing,
            "--page",
            "page0",
            "--renderer",
            "svg",
            "-o",
            &out,
        ];
        let (code, err) = run(&render);
        restore();
        assert_eq!(code, 1, "{err}");
        assert!(
            err.contains(r#""code":"io""#) && err.contains(r#""path":"--out""#),
            "{err}"
        );
        assert_eq!(std::fs::read(&out).unwrap(), b"before");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        assert_eq!(run(&render).0, 0);
        assert!(std::fs::read(&out).unwrap().starts_with(b"\x89PNG"));
    }
}
