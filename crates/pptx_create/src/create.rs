use crate::*;
use gostd::Result;
use gostd::errors::path_error;
use pptx_apply::ApplyResult;
use std::fs::File;
use std::io::Write;
use std::rc::Rc;

/// Options control a create.
#[derive(Clone, Default)]
pub struct Options {
    /// out is the file to write; it may be empty in a dry run.
    pub out: String,
    /// dry_run checks and applies the plan and writes nothing.
    pub dry_run: bool,
    /// ids supplies the creation ids and the clock; None: ids::default().
    pub ids: Option<Rc<dyn ids::Source>>,
    /// look is the slide size, the colours and the fonts of the deck.
    pub look: Look,
}

/// ONE_SLIDE is the plan of a create without one: a deck is opened to be
/// seen, so it gets an empty title slide.
const ONE_SLIDE: &[u8] = br#"{"ops":[{"op":"slide.add","layout":"slideLayout1"}]}"#;

/// run writes a new deck: the template with the plan of plan_text applied,
/// or with one empty title slide without a plan. A plan with base is
/// refused (invalid_plan, path base): there is no deck it could be about.
/// The result has no base; its parts are what the plan changed in the
/// template.
pub fn run(plan_text: Option<&[u8]>, opt: &Options) -> Result<ApplyResult> {
    if opt.out.is_empty() && !opt.dry_run {
        return Err(cli::err!(cli::CODE_USAGE, "out", "an output path is required").into());
    }
    let text = plan_text.unwrap_or(ONE_SLIDE);
    if !pptx_ops::parse_plan(text)?.base.is_empty() {
        return Err(cli::err!(cli::CODE_INVALID_PLAN, "base", "a new deck has no base").into());
    }
    let src = opt.ids.clone().unwrap_or_else(ids::default);
    let template = template(&opt.look, src.now())?;
    let (f, temp) = gostd::os::create_temp("", "pptx-create-", ".pptx")
        .map_err(|err| cli::err!(cli::CODE_IO, "", "create temporary deck: {err}"))?;
    let res = run_from(f, &temp, &template, text, opt, src);
    // Best-effort cleanup of a temporary file.
    drop(std::fs::remove_file(gostd::os::path(&temp)));
    res
}

/// run_from is the rest of run, on the temporary file f at temp, which run
/// removes after it.
fn run_from(
    mut f: File,
    temp: &str,
    template: &[u8],
    text: &[u8],
    opt: &Options,
    src: Rc<dyn ids::Source>,
) -> Result<ApplyResult> {
    let io = |what: &str, call: &str, err| {
        cli::err!(
            cli::CODE_IO,
            "",
            "{what} temporary deck: {}",
            path_error(call, temp, err)
        )
    };
    f.write_all(template)
        .map_err(|err| io("write", "write", err))?;
    drop(f);
    // A save keeps its source file's mode, so the template must carry the
    // new deck's: create_temp's 0600 would otherwise become it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            gostd::os::path(temp),
            std::fs::Permissions::from_mode(0o644),
        )
        .map_err(|err| io("set the mode of", "chmod", err))?;
    }
    let options = pptx_apply::Options {
        out: opt.out.clone(),
        dry_run: opt.dry_run,
        ids: Some(src.clone()),
        ..Default::default()
    };
    let mut res = pptx_apply::run(temp, text, &options)?;
    res.result.base.clear();
    res.result.unchanged = None;
    if opt.dry_run || !res.result.saved.is_empty() {
        return Ok(res);
    }
    // The plan changed nothing, so apply wrote nothing: the new deck is the
    // template as it is.
    let tx = pptx_ops::begin(temp, &[pptx_ops::with_ids(src)])?;
    let saved = tx
        .commit_to(&opt.out)
        .map_err(|err| cli::wrap(cli::CODE_IO, "", err));
    tx.rollback();
    saved?;
    res.result.saved = opt.out.clone();
    res.result.new_base = cli::hash(template);
    Ok(res)
}
