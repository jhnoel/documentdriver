use crate::*;
use pptx_ops::OPS;
use std::io::Write;

/// applyCommand is the grammar and help of pptx apply.
pub(crate) fn apply_command() -> cli::Command {
    let hidden = |name, value| cli::Flag {
        hidden: true,
        ..flag(name, value, &[], "")
    };
    cli::Command {
        name: "apply".into(),
        args: vec!["deck.pptx".into(), "plan.json|-".into()],
        json: true,
        summary: "apply a plan of operations, all or nothing".into(),
        flags: vec![
            flag("dry-run", "", &[], "do everything except write"),
            cli::out_flag(),
            flag(
                "changed",
                "ids|full",
                &["ids", "full"],
                "show changed objects as addresses only, or in full (default)",
            ),
            hidden("seed", "n"),
            hidden("clock", "rfc3339"),
        ],
        help: apply_help(),
        ..Default::default()
    }
}

/// apply_help is the text of pptx apply's help.
fn apply_help() -> String {
    format!(
        r#"Applies a plan (a JSON file, or - for stdin) to the deck and prints the
edit result: base and new_base (the deck's hash before and after), the
addresses given to aliases, every changed object as {} shows it,
deleted addresses, the hazards on the slides after the plan (new marks
those the plan introduced), the parts touched and unchanged ({{"parts": n}},
the parts that are as they were). Without -o the deck is replaced in place,
atomically; --dry-run prints the result and writes nothing. A plan that
fails changes no file.

plan: {{"ops": [{{"op": "object.move", "at": "slide3/s17", "dx": 10, "dy": 0}}]}}
optional plan fields: base (the hash {} shows: the plan is refused
if the deck has changed), units (pt, the default, or emu). ops holds at
least one operation; an unknown or repeated key and null are errors.

A plan that changes nothing writes no file, not even the one named: parts is
empty and new_base is base.

result: format, base, units, new_base (not on a dry run), dry_run, saved
(when a file was written), aliases (of what still exists), changed (each
object the plan made or changed; each slide added, copied or moved, or whose
notes changed, before its objects; first document, with the properties that
changed), deleted (slides, objects, rows, columns, equations, fields; both
lists in document order), hazards, parts and unchanged (how many parts are as
they were).

{}
`{}` lists the operations; `{}` gives one."#,
        cli::spell("pptx", "read"),
        cli::spell("pptx", "read"),
        pptx_apply::hazards_help("pptx"),
        cli::spell("pptx", "help ops"),
        cli::spell("pptx", "help <op>")
    )
}

/// opsIntro is the text above the generated operation list.
pub(crate) fn ops_intro() -> String {
    format!(
        r#"Operations of a pptx plan. Required fields first, optional in brackets.
at is an address as {read} shows it: slide3/s17, slide3/s17~2, or $name
for what an earlier operation's as created; the slide operations take a
slide, slide3. A slide's address is its part name and never changes when
slides are moved or deleted; only the index {read} lists does. Values
take the form {read} shows them in; lengths are points unless the plan
sets units.

as is letters, digits, _ and -, and each is given once. An address of
another form (slide3/zz, slide3/s2~0, row:01) is invalid_operation at the
field that holds it, before the deck is read; one that names nothing is
not_found there. Rows, columns, cells, equations and fields are counted as
the deck stands when the operation runs: after a row is inserted before row
2, the old row 2 is row:3. What an earlier operation deleted is not_found.
A table takes object.move, object.set of box, which sizes its rows and columns
in proportion, and object.delete; its cells text.set and text.replace, its
rows and columns the row and column operations. Merging, splitting and
formatting cells are not supported. The other objects of kind other (a chart,
SmartArt) are read only."#,
        read = cli::spell("pptx", "read")
    )
}

/// opsNotes is the text below it: what the field lists cannot say.
pub(crate) fn ops_notes() -> String {
    format!(
        r##"
Fields of object.add and object.set, as {} shows them:
  box [x, y, w, h], rot (degrees), flip_h, flip_v; geom (a preset) with adj,
  or path: the SVG subset M L H V C Q Z (absolute or relative; no arcs),
  relative to the box, or a list of {{d, fill, stroke}}; custom (--detail
  full) sets the sites (cxn) and text rectangle (rect).
  fill: "none" or a colour: "#FF0000", {{"scheme": "accent1"}}, or either
  changed by mods, in order: {{"scheme": "accent1", "mods":
  [{{"lum_mod": 75000}}]}} is accent1 at 75% luminance. A mod's number is
  the file's: a percentage in thousandths (75000 is 75%), a hue in 60000ths
  of a degree; inv, gray, comp, gamma and inv_gamma are names without a
  number.
  line: "none" or {{width, color, dash, cap, begin, end}}; begin and end are
  the arrowheads, "triangle" or {{"arrow": "triangle", "size": "large"}}.
  Connectors: from, to (points), first (h or v), from_glue and to_glue:
  "s12:top", the connection site nearest the middle of that side (or
  right, bottom, left) of an object on the same slide; "s12:3", the site
  by its number, from 0; "$name:right"; "none". A new connector's end
  that is glued needs no point; object.set of glue leaves the end where
  it is, so give from or to with it.
  Pictures: image (a PNG, JPEG or GIF file, or a part as shown), svg (an
  SVG file with image as its fallback, or none), crop, fit, fill_rect,
  locks.
  descr, title, hidden, tx_box (shapes), and text_block: the properties of
  the text's frame {} shows (valign, wrap, insets,
  autofit, vert, num_col, ...). Insets that leave no room for text
  (left+right >= width or top+bottom >= height) apply but report the
  text_overflow hazard.
  Four-sided values (insets, crop, fill_rect) are one number for all four
  sides or {{"left", "top", "right", "bottom"}}; sides left out keep their
  value.
html is the text body in the HTML {} shows (<p>, <ul> with
<li data-char="•">, <ol> with <li data-type="arabicPeriod">, <b>, <i>,
<u>, <s>, <a href>, <br>, <span style>, lang and data-* attributes).
Anything outside that grammar is refused, never dropped; what the HTML
does not show (east Asian and symbol fonts, kerning, proofing
state) is kept from the paragraph or run it replaces.
"##,
        cli::spell("pptx", "read"),
        cli::spell("pptx", "read --detail full"),
        cli::spell("pptx", "read")
    )
}

/// opDocs returns the reference of every operation `pptx help ops` lists, as
/// help prints it: the facts crates/sdkgen generates the Python package's
/// plan builder from.
pub fn op_docs() -> Vec<cli::OpDoc> {
    let doc = |d: &pptx_ops::OpDef| cli::OpDoc {
        name: d.name.into(),
        summary: d.summary.to_string(),
        fields: cli::field_docs(&*(d.new)(), None),
        rules: pptx_ops::op_notes(d.name)
            .rules
            .iter()
            .map(|l| l.to_string())
            .collect(),
        refuses: Vec::new(),
        example: cli::example(docs::PPTX_EXAMPLES, d.name),
    };
    OPS.iter().filter(|d| !d.pending).map(doc).collect()
}

/// opsHelp returns the full pptx operations help text with field notes.
pub(crate) fn ops_help() -> String {
    cli::ops_help("pptx", &ops_intro(), &op_docs()) + &ops_notes()
}

/// opHelp returns the help text for one named operation and whether it exists.
pub(crate) fn op_help(name: &str) -> Option<String> {
    let mut text = cli::find_op_help(&op_docs(), name)?;
    let refuses = pptx_ops::op_notes(name).refuses;
    if !refuses.is_empty() {
        text += "\nrefuses, and leaves:\n";
        for line in refuses {
            text += &format!("  {line}\n");
        }
    }
    Some(text)
}

/// runApply applies the parsed plan to the deck and writes its JSON result.
pub(crate) fn run_apply(p: &cli::Parsed, stdout: &mut dyn Write) -> gostd::Result<()> {
    let opt = pptx_apply::Options {
        changed_ids: p.get("changed") == "ids",
        dry_run: p.has("dry-run"),
        out: p.get("out").into(),
        // Hidden: deterministic mode for evals and the parity oracle.
        ids: cli::seed_clock(p)?,
    };
    let text = cli::read_plan(&p.args[1], &mut std::io::stdin())?;
    let res = pptx_apply::run(&p.args[0], &text, &opt).map_err(|err| {
        let value = |path: &str| cli::plan_text(&text, path);
        cli::with_existing(err, value, |path, address| {
            let (pkg, d, _) = crate::open_deck(&p.args[0]).ok()?;
            let _open = pptx_apply::Opened(pkg);
            if path.ends_with(".layout") {
                let (all, _) = d.layouts();
                let ids: Vec<String> = all
                    .iter()
                    .map(|l| pptx_model::short_name(&l.part))
                    .collect();
                return Some(cli::exist("layouts", &ids));
            }
            crate::there(&d, address)
        })
    })?;
    p.write_result(stdout, &res.json()?)
}

/// htmlHelp is `pptx help html`.
pub(crate) fn html_help() -> String {
    format!(
        r##"HTML in pptx results and plans.

{read} writes an object's text body as HTML in html; a plan writes it
in html (text.set, object.add, object.set). The input is HTML5: end tags
HTML makes optional may be left out, <br> needs no slash, attribute values
need no quotes, named character references work. Anything a text body
cannot store is refused, never dropped: an element or attribute not listed
here, an end tag with nothing to close, an element left open, a comment.
The error's path names the attribute or element (ops[1].html@class).

Elements:
  <p>                      a paragraph; bare text or inline elements alone
                           are one paragraph
  <ul>, <ol>, <li>         bulleted and numbered paragraphs (levels are
                           data-level, not nested lists). Every <li> names
                           its bullet, data-char in <ul> and data-type (the
                           numbering scheme) in <ol>:
                             <ul><li data-char="•">text</li></ul>
                             <ol><li data-type="arabicPeriod">text</li></ol>
                           For the bullet the layout gives a placeholder's
                           text, write <p>
  <b> <i> <u> <s>          bold, italic, underline, strike
  <a href title            a hyperlink: http, https, mailto or tel. A link
   data-href>              of another kind that the file has (to a slide, an
                           action, a file) shows as href="#" with its target
                           in data-href; it stays when sent back where it is,
                           and is refused anywhere else
  <span style lang>        run formatting
  <br>                     a line break (a line feed in the text is a
                           space)
  <opaque data-ref         an equation (its content is not shown) or a
   data-kind data-text>    field (a slide number, a date), a placeholder
                           read writes: data-ref is its address,
                           slide3/s17/equation:1 or slide3/s17/field:1;
                           data-kind and a field's data-text, the text
                           shown last, are derived. Sent back it stays an
                           equation or field, where it stands in the html;
                           leaving one out is refused unless text.set's
                           delete lists it. A field takes the formatting
                           around it

Attributes: the ones {read} writes on these elements (style with the
properties it shows, lang, dir, href and data-* such as data-level, the
level of a paragraph, 1 to 9). Send them back as read; an attribute or
style property the grammar does not have is refused by name. data-bu-size
is 25% to 400% of the text (at most three decimals), points or text; a
font-size 1pt to 4000pt. A colour is color:#1F4E79, with or without the #, or
color:var(--accent1) for one of the theme. font-weight:bold,
font-style:italic and text-decoration:underline or line-through are the
<b>, <i>, <u> and <s> they mean.

A value outside what its attribute takes (an unknown colour, alignment,
underline or numbering, an empty data-char, a negative size, a language
with a space) is invalid_operation in new text, and kept where the text
already holds it. Scripts, event handlers, stylesheets,
comments, other elements and wrongly nested tags are refused; <br/> and
<opaque .../> may be written closed. A theme font no CSS variable can name
is shown in quotes ('+mj lt').

A value the file stores that the HTML does not show (east Asian and symbol
fonts, kerning, proofing state) is kept from the paragraph or run the
html replaces.
"##,
        read = cli::spell("pptx", "read")
    )
}
