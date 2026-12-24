use crate::*;
use gostd::Result;
use gostd::errors::io_text;
use std::io::Write;

/// The keys of what media prints.
const MEDIA_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &[cli::BASE],
    keys: &[
        cli::key("saved", "the file written"),
        cli::key("image", "the part that holds the image"),
        cli::key("type", "its content type"),
        cli::key("bytes", "its size"),
        cli::key("sha256", "its hash"),
        cli::maybe("px", "[width, height] in pixels, when they can be told"),
    ],
}];

/// mediaCommand is the grammar and help of vsdx media.
pub(crate) fn media_command() -> cli::Command {
    let help = r#"Writes the bytes of one image to the file named by -o (required).
address is a picture (page0/s5) or a media part as read shows it in
image (/visio/media/image1.png); anything else is not_found, and a
picture whose image is missing or cannot be read unreadable_target. It is the
only way vsdx gives out image bytes: read never inlines them. It
writes only -o."#
        .to_string();
    cli::Command {
        name: "media".into(),
        args: vec!["drawing.vsdx".into(), "address".into()],
        arg_hint: format!(
            "`{}` shows the address of each object of a page",
            cli::spell("vsdx", "read <file> <pageN>")
        ),
        flags: vec![cli::required_out_flag()],
        json: true,
        results: MEDIA_RESULTS,
        summary: "write the bytes of one image to a file".into(),
        help,
        ..Default::default()
    }
}

/// runMedia is the media handler: the part is streamed into a
/// temporary file next to -o, renamed into place once complete, so a
/// failed extraction leaves no partial file. A device or a pipe is not
/// replaced: it gets the bytes once all of them are there.
pub(crate) fn run_media(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let out = p.get("out");
    if out.is_empty() {
        return Err(cli::err!(cli::CODE_USAGE, "-o", "media needs -o, the file to write").into());
    }
    let input = read_input(&p.args[0])?;
    let extract = |w: &mut dyn Write| {
        vsdx_read::media(&input, &cli::hash(&input), &p.args[1], w)
            .map_err(|err| with_there(invalid_document(err), &input, &p.args[1]))
    };
    let res = if opc::writes_into(out) {
        let mut data = Vec::new();
        extract(&mut data).and_then(|res| {
            opc::write_file(out, &data, 0o600).map_err(|err| cli::wrap(cli::CODE_IO, "-o", err))?;
            Ok(res)
        })
    } else {
        let (mut tmp, name) = gostd::os::create_temp(&gostd::path::dir(out), ".vsdx-media-", "")
            .map_err(|err| cli::err!(cli::CODE_IO, "-o", "write the image: {err}"))?;
        let res = extract(&mut tmp);
        drop(tmp);
        let res = res.and_then(|res| rename(&name, out).map(|()| res));
        // Gone when it was renamed into place.
        drop(std::fs::remove_file(gostd::os::path(&name)));
        res
    };
    let mut res = res?;
    res.saved = out.to_string();
    p.write_result(stdout, &cli::marshal(&res)?)
}

/// Moves the complete temporary file into place as out.
fn rename(temp: &str, out: &str) -> Result<()> {
    let fault = if std::fs::symlink_metadata(gostd::os::path(out)).is_ok_and(|m| m.is_dir()) {
        "file exists".to_string()
    } else {
        match std::fs::rename(gostd::os::path(temp), gostd::os::path(out)) {
            Ok(()) => return Ok(()),
            Err(e) => io_text(&e),
        }
    };
    Err(cli::err!(
        cli::CODE_IO,
        "-o",
        "write the image: rename {temp} {out}: {fault}"
    )
    .into())
}
