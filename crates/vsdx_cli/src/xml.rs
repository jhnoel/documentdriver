use crate::*;
use gostd::Result;
use gostd::fmt::q;
use std::io::Write;

/// xmlCommand is the grammar and help of vsdx xml.
pub(crate) fn xml_command() -> cli::Command {
    let help = [
        "Prints the exact source bytes of one shape, addressed as ",
        &cli::spell("vsdx", "read"),
        " shows
it (page0/s17, master2/s5), its nested shapes included. The output is
XML, not JSON; --pretty sets each element that holds no text on a line
of its own.",
    ]
    .concat();
    cli::Command {
        name: "xml".into(),
        xml: true,
        args: vec!["drawing.vsdx".into(), "address".into()],
        arg_hint: format!(
            "`{}` shows the address of each object of a page",
            cli::spell("vsdx", "read <file> <pageN>")
        ),
        summary: "print the source XML of one shape".into(),
        help,
        ..Default::default()
    }
}

/// runXML is the xml handler (chunk C1): read.XML, bytes and a newline.
/// An address that is not a shape address (no slash, as pptx xml
/// refuses a bare slide name) is usage; a well-formed shape address
/// that names nothing is read.XML's not_found.
pub(crate) fn run_xml(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    if p.args[1]
        .split_once('/')
        .is_none_or(|(_, id)| id.is_empty())
    {
        let (address, read) = (q(&p.args[1]), cli::spell("vsdx", "read"));
        let message = format!(
            "{address} is not a shape address; give one as {read} shows it, such as page0/s5"
        );
        return Err(cli::Error::new(cli::CODE_USAGE, "", message).into());
    }
    let input = read_input(&p.args[0])?;
    let mut out = p.xml(
        vsdx_read::xml(&input, &p.args[1])
            .map_err(|err| with_there(invalid_document(err), &input, &p.args[1]))?,
    );
    out.push(b'\n');
    stdout.write_all(&out).map_err(|err| {
        cli::err!(
            cli::CODE_IO,
            "",
            "write the result: {}",
            gostd::errors::io_text(&err)
        )
        .into()
    })
}

/// Adds what the drawing has to the hint of an address that names nothing.
pub(crate) fn with_there(err: gostd::Error, input: &[u8], address: &str) -> gostd::Error {
    match err.downcast_ref::<cli::Error>() {
        Some(e) if e.code == cli::CODE_NOT_FOUND && e.hint.is_empty() => {
            let hint = vsdx_read::there(input, address).unwrap_or_default();
            e.clone().with_hint(hint).into()
        }
        _ => err,
    }
}

/// htmlHelp is `vsdx help html` (chunk C1 writes it from the grammar of
/// text.Render; docs/contract.md, section 7).
pub(crate) fn html_help() -> String {
    [
        "HTML in vsdx results and plans (docs/contract.md, section 7).

",
        &cli::spell("vsdx", "read"),
        r#" writes a shape's text as HTML in html; a plan writes it in
html (text.set, object.add). The input is HTML5: end tags HTML makes
optional may be left out, <br> needs no slash, attribute values need
no quotes, named character references work. Anything the text cannot
store is refused, never dropped: an element or attribute not listed
here, an end tag with nothing to close, an element left open, a
comment. All of a plan's faults are found together, before the drawing
is opened, and an error's path names the element or attribute:
ops[0].html<a>, ops[1].html@bogus.

Elements:
  <p>                      a paragraph
  <ul>, <li>               bulleted paragraphs
  <b> <i> <u> <s>          bold, italic, underline, strike
  <span style>             run formatting
  <br/>                    a line break
  <opaque data-ref data-kind data-text>
                           a field placeholder

Attributes: style on <p>, <li> and <span> (the CSS properties below),
data-color on <span> (its colour; beside color, the same one),
data-char on <li> (the bullet character), and data-ref, data-kind and
data-text on <opaque> (data-kind is "field", data-text the cached
text). Send them back as read; an attribute or style property the
grammar does not have is refused by name.

CSS properties in a <span> style: font-weight, font-style,
text-decoration (the normal/none forms), font-size, color,
font-family. font-size is at least 1pt, a color is #RRGGBB (RRGGBB and
#RGB are taken too), and font-family is one name, not a list.
CSS properties in a paragraph style: text-align, line-height,
margin-top, margin-bottom, margin-left, margin-right, text-indent.

The HTML shows only the text's own formatting, never what it inherits
from style sheets or its master. A trailing line feed of the stored
text adds no empty paragraph. What the HTML does not show (tab runs,
subscript and superscript position, case, small caps, double
underline, letter spacing, Asian fonts, force-justify) is kept from
the run or paragraph replaced.
"#,
    ]
    .concat()
}
