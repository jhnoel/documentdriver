use crate::*;
use gostd::json::Number;
use gostd::strings;
use pptx_apply::Opened;
use std::io::Write;

/// The keys of what render prints.
const RENDER_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &[],
    keys: &[
        cli::key("saved", "the file written"),
        cli::key("px", "[width, height] of the picture, in pixels"),
        cli::key(
            "size",
            "[width, height] of what is drawn, in points: the slide's",
        ),
        cli::maybe(
            "region",
            "with --region content: [x, y, width, height] of what the picture shows, in points",
        ),
        cli::key("scale", "pixels for a point"),
        cli::key("hidden", "true when the slide is hidden"),
        cli::key("key", "the numbers drawn, each {\"n\", \"id\"}"),
    ],
}];

/// renderCommand is the grammar and help of pptx render.
pub(crate) fn render_command() -> cli::Command {
    cli::Command {
        name: "render".into(),
        args: vec!["deck.pptx".into()],
        place: Some(SLIDE_PLACE),
        json: true,
        results: RENDER_RESULTS,
        summary: "rasterise a slide to a PNG, with optional overlays".into(),
        flags: vec![
            cli::Flag {
                required: true,
                ..flag("slide", "slideN", &[], "the slide (required)")
            },
            cli::required_out_flag(),
            flag("overlay", "ids,sites,glue", &[], "marks to draw"),
            flag(
                "ids",
                "ids",
                &[],
                "limit the marks to these objects and their descendants",
            ),
            flag(
                "region",
                render::CONTENT,
                &[render::CONTENT],
                &render::REGION_HELP.replace("page", "slide"),
            ),
            flag("scale", "n", &[], "pixels per point (default 1.5)"),
        ],
        help: format!(
            r#"Rasterises one slide through headless LibreOffice to the PNG named by -o
(required). Overlays are drawn in slide coordinates: ids tags each object
(dense slides get numbers, listed in the result's key), sites dots each
connection site with its index, glue rings each glued connector end. Marks
come from the read model, so site labels equal the indices {}
--detail sites reports."#,
            cli::spell("pptx", "read")
        ),
        ..Default::default()
    }
}

/// runRender rasterises one slide to a PNG and writes the JSON result.
pub(crate) fn run_render(p: &cli::Parsed, stdout: &mut dyn Write) -> gostd::Result<()> {
    let (deck, slide, out) = (&p.args[0], p.get("slide"), p.get("out"));
    if slide.is_empty() {
        let mut err = cli::err!(cli::CODE_USAGE, "--slide", "render needs --slide");
        if let Ok((_pkg, d)) = pptx_model::open(deck) {
            err = err.with_hint(slides_hint(&d));
        }
        return Err(err.into());
    }
    if out.is_empty() {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "--out",
            "render needs -o, the PNG to write"
        )
        .into());
    }
    let ids: Vec<String> = (p.get("ids").split(',').map(strings::trim_space))
        .filter(|id| !id.is_empty())
        .map(String::from)
        .collect();
    let (pkg, d, _) = open_deck(deck)?;
    let opened = Opened(pkg);
    let s = read_slide(&d, slide, "--slide")?;
    check_ids(&d, &s, &ids)?;
    drop(s);
    drop((d, opened));
    let short = |id: String| {
        id.split_once('/')
            .map_or(id.clone(), |(_, short)| short.into())
    };
    let ids: Vec<String> = ids.into_iter().map(short).collect();
    let mut scale = pptx_render::DEFAULT_SCALE;
    if p.has("scale") {
        scale = render::parse_scale(p.get("scale"))
            .map_err(|err| cli::wrap(cli::CODE_USAGE, "--scale", err))?;
    }
    let ov = render::parse_overlay(p.get("overlay"))
        .map_err(|err| cli::wrap(cli::CODE_USAGE, "--overlay", err))?;
    // The deck is opened first, so a file that is not one is
    // invalid_document, as from read, before LibreOffice is looked for.
    check_deck(deck)?;
    let r = pptx_render::new().map_err(|err| cli::wrap(cli::CODE_IO, "", err))?;
    let done = draw_slide(&r, deck, slide, scale, &ids, ov);
    // The scratch files are removed on every path; failing to adds nothing.
    drop(r.close());
    let (res, key) = done?;
    let mut buf = Vec::new();
    let (image, region) = render::crop_region(res.image, p.get("region"), scale);
    pptx_render::encode_png(&mut buf, &image)?;
    opc::write_file(out, &buf, 0o644).map_err(|err| cli::wrap(cli::CODE_IO, "--out", err))?;
    let b = image.bounds();
    let result = render::RenderResult {
        region,
        saved: out.into(),
        px: [b.dx(), b.dy()],
        size: [
            Number(geom::format_num(res.info.w)),
            Number(geom::format_num(res.info.h)),
        ],
        scale,
        hidden: res.info.hidden,
        key: key
            .into_iter()
            .map(|k| render::KeyEntry {
                n: k.n,
                id: format!("{slide}/{}", k.id),
            })
            .collect(),
    };
    p.write_result(stdout, &cli::marshal(&result)?)
}

/// draw_slide rasterises the slide and paints the overlays ov selects,
/// returning the key of the numbers drawn.
fn draw_slide(
    r: &pptx_render::Renderer,
    deck: &str,
    slide: &str,
    scale: f64,
    ids: &[String],
    ov: render::Overlay,
) -> gostd::Result<(pptx_render::RenderResult, Vec<render::KeyEntry>)> {
    let failed = |err| cli::wrap(cli::CODE_OPERATION_FAILED, "", err);
    let opt = pptx_render::Options {
        scale,
        ..Default::default()
    };
    let mut res = r.slide(deck, slide, opt).map_err(failed)?;
    let mut key = Vec::new();
    if ov.ids || ov.sites || ov.glue {
        let marks = slide_marks(deck, &res.info.part, ids).map_err(failed)?;
        let (w, h) = (res.info.w, res.info.h);
        key = pptx_render::draw(&mut res.image, w, h, &marks, ov);
    }
    Ok((res, key))
}
