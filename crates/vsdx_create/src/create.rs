use crate::*;
use gostd::Result;
use gostd::errors::path_error;
use plan::PlanResult;
use std::fs::File;
use std::io::Write;
use std::rc::Rc;

/// Options control a create.
#[derive(Clone, Default)]
pub struct Options {
    /// The file to write; a dry run needs none.
    pub out: String,
    pub dry_run: bool,
    /// the clock of docProps/core.xml; nil: ids.Default()
    pub ids: Option<Rc<dyn ids::Source>>,
}

/// Run writes the blank drawing with plan p applied when p is not nil.
/// A plan with base is refused (invalid_plan, path base). Without a plan
/// the template is written unchanged. Chunk CR1.
pub fn run(p: Option<&vsdx_ops::Plan>, opt: &Options) -> Result<PlanResult> {
    if p.is_some_and(|p| !p.base.is_empty()) {
        return Err(cli::err!(cli::CODE_INVALID_PLAN, "base", "a new drawing has no base").into());
    }
    if opt.out.is_empty() && !opt.dry_run {
        return Err(cli::err!(cli::CODE_USAGE, "out", "an output path is required").into());
    }
    let src = opt.ids.clone().unwrap_or_else(ids::default);
    let template = template(src.now())?;
    let (f, temp) = gostd::os::create_temp("", "vsdx-create-", ".vsdx")
        .map_err(|err| cli::err!(cli::CODE_IO, "", "create temporary drawing: {err}"))?;
    let res = run_from(f, &temp, &template, p, opt, src);
    // Best-effort cleanup of a temporary file.
    drop(std::fs::remove_file(gostd::os::path(&temp)));
    res
}

/// The rest of run, on the temporary file f at temp, which run removes
/// after it.
fn run_from(
    mut f: File,
    temp: &str,
    template: &[u8],
    p: Option<&vsdx_ops::Plan>,
    opt: &Options,
    src: Rc<dyn ids::Source>,
) -> Result<PlanResult> {
    f.write_all(template).map_err(|err| {
        cli::err!(
            cli::CODE_IO,
            "",
            "write temporary drawing: {}",
            path_error("write", temp, err)
        )
    })?;
    drop(f);
    // The saves below preserve their source file's mode, as apply does
    // for its input, so the template must carry the drawing's mode:
    // create_temp's 0600 would otherwise become the output's mode.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            gostd::os::path(temp),
            std::fs::Permissions::from_mode(0o644),
        )
        .map_err(|err| {
            cli::err!(
                cli::CODE_IO,
                "",
                "set temporary drawing mode: {}",
                path_error("chmod", temp, err)
            )
        })?;
    }
    let Some(p) = p else {
        return blank(temp, template, opt);
    };
    let options = vsdx_apply::Options {
        out: opt.out.clone(),
        dry_run: opt.dry_run,
        ids: Some(src.clone()),
        ..Default::default()
    };
    let mut res = vsdx_apply::run(temp, Some(p), &options)?;
    res.base.clear();
    res.unchanged = None;
    if opt.dry_run || !res.saved.is_empty() {
        return Ok(res);
    }
    commit(temp, &opt.out, src)?;
    res.saved = opt.out.clone();
    res.new_base = cli::hash(template);
    Ok(res)
}

/// blank returns the result of a create with no plan: a dry run writes
/// nothing, otherwise the template is committed unchanged to opt.Out.
/// The result's Base is empty and NewBase the hash of the template.
pub(crate) fn blank(temp: &str, template: &[u8], opt: &Options) -> Result<PlanResult> {
    let mut res = plan::new_result();
    res.dry_run = opt.dry_run;
    if opt.dry_run {
        return Ok(res);
    }
    commit(temp, &opt.out, opt.ids.clone().unwrap_or_else(ids::default))?;
    res.saved = opt.out.clone();
    res.new_base = cli::hash(template);
    Ok(res)
}

/// commit writes the drawing at temp to out unchanged, through the
/// plan transaction's atomic copy path, with src as the id source.
pub(crate) fn commit(temp: &str, out: &str, src: Rc<dyn ids::Source>) -> Result<()> {
    let ws = vsdx_edit::begin(temp, &[plan::with_ids(src)])?
        .expect("begin returns the workspace it opened");
    let tx = ws.tx().expect("begin sets the workspace's transaction");
    let saved = tx
        .commit_to(out)
        .map_err(|err| cli::wrap(cli::CODE_IO, "", err));
    tx.rollback();
    saved
}
