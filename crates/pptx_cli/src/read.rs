use crate::*;
use gostd::{fmt::q, strings};
use pptx_apply::Opened;
use pptx_model::{Deck, Slide};
use std::io::{Read, Write};
use std::rc::Rc;

/// The argument that is short for --slide.
pub(crate) const SLIDE_PLACE: cli::Place = cli::Place {
    name: "slideN",
    flags: &["slide"],
    flag: |_| "slide",
};

/// readCommand is the grammar and help of pptx read.
pub(crate) fn read_command() -> cli::Command {
    cli::Command {
        name: "read".into(),
        args: vec!["deck.pptx".into()],
        place: Some(SLIDE_PLACE),
        json: true,
        summary: "list the slides, or show one slide's objects".into(),
        flags: vec![
            flag(
                "slide",
                "slideN",
                &[],
                "show this slide's objects (a part name such as slide3)",
            ),
            flag(
                "format",
                "json|svg",
                &["json", "svg"],
                "the view: JSON (default) or SVG",
            ),
            flag(
                "detail",
                "sites|full",
                &["sites", "full"],
                "add connection sites, or every modelled property with its origin",
            ),
            flag(
                "ids",
                "ids",
                &[],
                "only these objects and their descendants (slide3/s12,slide3/s13)",
            ),
            flag(
                "region",
                "x,y,w,h",
                &[],
                "only objects whose box intersects this one",
            ),
            flag(
                "units",
                "pt|emu",
                &["pt", "emu"],
                "units of lengths (default pt)",
            ),
        ],
        help: r#"Without --slide, lists the slides in presentation order with part names,
titles and object counts, each slide's speaker notes (the text of its notes
slide's body placeholder) as speaker_notes, HTML in text.set's grammar, when it has a
notes slide (slide.set_speaker_notes takes that value), and the slide layouts
slide.add makes slides from. With --slide, prints the slide's objects in
paint order (first is bottom). Every result starts with base, the deck's
hash, and has notes: what the tool left out or could not read (a list,
beside the slides). Read never writes.

The list: base, units, slides (id, index, part, title, objects, speaker_notes),
layouts (id, part, name, type, master, placeholders), properties (the core
properties the deck stores: title, subject, creator, keywords, description,
category, content_status, last_modified_by, revision, created, modified),
hazards (always empty here: a slide's come with --slide) and notes. A slide or layout that cannot be read is left out, with a note,
and the others keep their index.

A slide: base, slide, units, size, colors, fonts, objects, hazards, notes.
An object has id, kind (shape, connector, picture, group, other), name and
what applies of parent, ph, box, rot, flip_h, flip_v, geom, fill, line, html,
text, from, to, from_glue, to_glue, from_side, to_side, image, crop, hidden.
html is what text.set takes; text is the plain text text.replace searches.
A table is kind other with cols, rows and cells: {"html"}, with column_span
and row_span, {"merged": true} for a cell another covers, {} for one without
text. A value the file stores outside its range is shown as stored. An
object whose id is empty or holds /, #, : or ~ has no address and is left
out, with a note."#
            .into(),
        ..Default::default()
    }
}

/// openDeck reads the deck file and opens it; base is the hash of its
/// bytes.
pub(crate) fn open_deck(path: &str) -> gostd::Result<(Rc<opc::Package>, Rc<Deck>, String)> {
    let base = pptx_apply::hash_file(path)
        .map_err(|err| cli::err!(cli::CODE_IO, "", "read the deck: {err}"))?;
    let (p, d) =
        pptx_model::open(path).map_err(|err| cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err))?;
    Ok((p, d, base))
}

/// check_deck fails as open_deck does for a file that is no deck, without
/// hashing it.
pub(crate) fn check_deck(path: &str) -> gostd::Result<()> {
    let readable = std::fs::File::open(gostd::os::path(path)).and_then(|mut f| f.read(&mut [0]));
    if readable.is_err() {
        return open_deck(path).map(drop); // for its error
    }
    let (p, _) =
        pptx_model::open(path).map_err(|err| cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err))?;
    Ok(p.close()
        .map_err(|err| cli::err!(cli::CODE_IO, "", "close the deck: {err}"))?)
}

/// readSlide resolves and reads one slide of an open deck.
pub(crate) fn read_slide(d: &Deck, slide: &str, flag: &str) -> gostd::Result<Rc<Slide>> {
    let part = d.resolve_slide(slide).map_err(|err| {
        let names: Vec<String> = d.slides.iter().map(|s| pptx_model::short_name(s)).collect();
        cli::err!(cli::CODE_NOT_FOUND, flag, "{err}").with_hint(cli::exist("slides", &names))
    })?;
    d.read_slide(&part).map_err(|err| {
        cli::because(
            cli::CODE_UNREADABLE_TARGET,
            flag,
            "the slide cannot be read",
            &err,
        )
        .into()
    })
}

/// runRead reads slides or one slide from the deck and writes JSON or SVG.
pub(crate) fn run_read(p: &cli::Parsed, stdout: &mut dyn Write) -> gostd::Result<()> {
    let mut opt = pptx_view::Options {
        detail: p.get("detail").into(),
        units: p.get("units").into(),
        ..Default::default()
    };
    opt.ids.extend(
        p.get("ids")
            .split(',')
            .map(strings::trim_space)
            .filter(|id| !id.is_empty())
            .map(String::from),
    );
    let region = p.get("region");
    if !region.is_empty() {
        opt.region = Some(
            cli::parse_region(region).map_err(|err| cli::wrap(cli::CODE_USAGE, "--region", err))?,
        );
    }
    let (pkg, d, base) = open_deck(&p.args[0])?;
    let _open = Opened(pkg);
    if !p.has("slide") {
        for f in ["format", "detail", "ids", "region", "units"] {
            if p.has(f) && !(f == "format" && p.get(f) == "json") {
                return Err(cli::err!(
                    cli::CODE_USAGE,
                    format!("--{f}"),
                    "--{f} goes with --slide"
                )
                .into());
            }
        }
        let (list, som) = d.readable();
        let (lays, om) = d.layouts();
        let (props, pom) = d.properties();
        let out = pptx_view::slide_list(&list, &lays, &props, &[som, om, pom].concat(), &base)?;
        return p.write_result(stdout, &out);
    }
    opt.base = base;
    let s = read_slide(&d, p.get("slide"), "--slide")?;
    if p.get("format") == "svg" {
        stdout.write_all(&pptx_view::svg(&s, &opt)?)?;
        return Ok(());
    }
    p.write_result(stdout, &pptx_view::json(&s, &opt)?)
}

/// xmlCommand is the grammar and help of pptx xml.
pub(crate) fn xml_command() -> cli::Command {
    cli::Command {
        name: "xml".into(),
        xml: true,
        args: vec!["deck.pptx".into(), "address".into()],
        summary: "print the source XML of one object".into(),
        help: format!(
            r#"Prints the exact source bytes of one object, addressed as {} shows
it (slide3/s17, or slide3/s17~2 for the second object with id 17). An
object inside mc:AlternateContent prints the whole AlternateContent
element. The output is XML, not JSON; --pretty sets each element that
holds no text on a line of its own."#,
            cli::spell("pptx", "read")
        ),
        ..Default::default()
    }
}

/// runXML prints the source XML of the addressed object.
pub(crate) fn run_xml(p: &cli::Parsed, stdout: &mut dyn Write) -> gostd::Result<()> {
    let Some((slide, id)) = p.args[1].split_once('/').filter(|(_, id)| !id.is_empty()) else {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "",
            "{} is not an object address; give one as {} shows it, such as slide3/s17",
            q(&p.args[1]),
            cli::spell("pptx", "read")
        )
        .into());
    };
    let (pkg, d, _) = open_deck(&p.args[0])?;
    let _open = Opened(pkg);
    let s = read_slide(&d, slide, "")?;
    let found = s.objects.borrow().iter().find(|o| o.id == id).cloned();
    let Some(o) = found else {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "", "no object {id} on {}", s.name).into());
    };
    let mut xml = p.xml(o.xml());
    xml.push(b'\n');
    stdout.write_all(&xml)?;
    Ok(())
}
