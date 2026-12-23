use crate::*;
use cli::{CODE_INVALID_PLAN, CODE_IO, CODE_USAGE};
use std::rc::Rc;

/// Options control a create.
#[derive(Clone, Default)]
pub struct Options {
    /// Out is the file to write (required); DryRun writes nothing.
    pub out: String,
    pub dry_run: bool,
    /// Recalc, when set, is apply's --recalc step (create --recalc).
    pub recalc: Option<Rc<xlsx_apply::RecalcOptions>>,
    /// IDs supplies fresh ids and the clock (None: the real ones).
    pub ids: Option<Rc<dyn ids::Source>>,
}

/// Run writes the blank workbook, with plan p applied when p is not nil
/// (chunk G16). The template is written to a temporary file and opened as
/// a plan transaction (plan.Begin); without a plan, or with a plan that
/// changes nothing, the transaction commits the template unchanged to
/// Out (plan.Tx.CommitTo, a byte copy); with one, apply.Run on the
/// temporary file with Out. A plan with base is refused (invalid_plan,
/// path base: the new workbook has no base yet). The result is apply's
/// (Base empty; Saved Out; NewBase the hash of Out); with DryRun nothing
/// is written and NewBase and Saved are empty.
pub fn run(
    p: Option<&mut xlsx_ops::Plan>,
    opt: &Options,
) -> std::result::Result<xlsx_apply::ApplyResult, gostd::Error> {
    if p.as_ref().is_some_and(|p| !p.base.is_empty()) {
        return Err(cli::err!(CODE_INVALID_PLAN, "base", "a new workbook has no base").into());
    }
    if opt.out.is_empty() && !opt.dry_run {
        return Err(cli::err!(CODE_USAGE, "out", "an output path is required").into());
    }
    let template = template()?;
    let f = TempWorkbook::write(&template)?;
    let mut blank = xlsx_ops::Plan::default();
    let mut apply_opt = xlsx_apply::Options::default();
    apply_opt.out = opt.out.clone();
    apply_opt.dry_run = opt.dry_run;
    apply_opt.recalc = opt.recalc.clone();
    apply_opt.ids = opt.ids.clone();
    let mut res = xlsx_apply::run(&f.path, p.unwrap_or(&mut blank), &apply_opt)?;
    res.base.clear();
    if opt.dry_run || !res.saved.is_empty() {
        return Ok(res);
    }
    // apply deliberately does not write a no-op. A create must still
    // write the template, using the transaction's atomic copy path.
    let mut open_err = None;
    let tx = plan::begin(
        &f.path,
        &mut |pkg| {
            let opened = xlsx_edit::new(pkg);
            open_err = opened.as_ref().err().cloned();
            Rc::new(Opened(opened)) as Rc<dyn plan::Workspace>
        },
        &[],
    )?;
    let committed = match open_err {
        Some(err) => Err(err),
        None => tx
            .commit_to(&opt.out)
            .map_err(|err| cli::wrap(CODE_IO, "", err)),
    };
    tx.rollback();
    committed?;
    res.saved = opt.out.clone();
    res.new_base = cli::hash(&template);
    Ok(res)
}

/// Opened is the workspace of the blank workbook, or the error that made
/// opening it fail.
struct Opened(gostd::Result<Rc<xlsx_edit::Workspace>>);

impl plan::Workspace for Opened {
    fn verify(&self) -> gostd::Result<()> {
        match &self.0 {
            Ok(ws) => ws.verify(),
            Err(err) => Err(err.clone()),
        }
    }

    fn release(&self) {
        if let Ok(ws) = &self.0 {
            plan::Workspace::release(&**ws);
        }
    }
}

/// TempWorkbook is a temporary workbook file, removed when it is dropped.
struct TempWorkbook {
    path: String,
}

impl TempWorkbook {
    /// write makes a new file named xlsx-create-*.xlsx in the system's
    /// temporary directory, readable by its owner only, holding data.
    fn write(data: &[u8]) -> gostd::Result<TempWorkbook> {
        use std::io::Write;
        let failed = |what: &str, err: gostd::Error| {
            cli::err!(CODE_IO, "", "{what} temporary workbook: {err}")
        };
        let mut open = std::fs::OpenOptions::new();
        open.read(true).write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
        let dir = gostd::os::path(&gostd::os::temp_dir()).into_owned();
        let mut tries = 0;
        let (mut file, path) = loop {
            let mut r = [0; 4];
            gostd::rand::fill(&mut r).map_err(|err| failed("create", err))?;
            let path = dir.join(format!("xlsx-create-{}.xlsx", u32::from_le_bytes(r)));
            let path = gostd::os::text(path.as_ref());
            match open.open(gostd::os::path(&path)) {
                Ok(file) => break (file, path),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists && tries < 10000 => {
                    tries += 1
                }
                Err(err) => {
                    return Err(
                        failed("create", gostd::errors::path_error("open", &path, err)).into(),
                    );
                }
            }
        };
        let f = TempWorkbook { path };
        file.write_all(data)
            .map_err(|err| failed("write", gostd::errors::path_error("write", &f.path, err)))?;
        // The saves give the output its source's mode, as apply does, and
        // 0600 is not the mode of a new workbook.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::Permissions::from_mode(0o644);
            file.set_permissions(mode).map_err(|err| {
                cli::err!(
                    CODE_IO,
                    "",
                    "set temporary workbook mode: {}",
                    gostd::errors::path_error("chmod", &f.path, err)
                )
            })?;
        }
        Ok(f)
    }
}

impl Drop for TempWorkbook {
    fn drop(&mut self) {
        // Best-effort cleanup of a temporary file.
        let _ = std::fs::remove_file(gostd::os::path(&self.path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// Dir is a test's own directory, removed when it is dropped.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir()
                .join(format!("xlsx-create-test-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            Dir(d)
        }
        fn file(&self, name: &str) -> String {
            self.0.join(name).to_string_lossy().into_owned()
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn to(out: &str) -> Options {
        Options {
            out: out.into(),
            ..Default::default()
        }
    }

    fn code(err: gostd::Error) -> (String, String) {
        err.with_as(|e: &cli::Error| (e.code.to_string(), e.path.to_string()))
            .unwrap()
    }

    #[test]
    fn a_temporary_workbook_goes_with_its_value() {
        let f = TempWorkbook::write(b"data").unwrap();
        let path = f.path.clone();
        assert_eq!(std::fs::read(&path).unwrap(), b"data");
        drop(f);
        assert!(!Path::new(&path).exists());
    }

    #[test]
    fn refusals_write_nothing() {
        let dir = Dir::new("refusal");
        let out = dir.file("out.xlsx");
        let mut p = xlsx_ops::Plan {
            base: "some base".into(),
            ..Default::default()
        };
        let err = run(Some(&mut p), &to(&out)).err().unwrap();
        assert_eq!(
            code(err),
            (CODE_INVALID_PLAN.to_string(), "base".to_string())
        );
        assert!(!Path::new(&out).exists());
        let err = run(None, &to("")).err().unwrap();
        assert_eq!(code(err).0, CODE_USAGE);
    }

    #[test]
    fn a_blank_create_is_the_template() {
        let dir = Dir::new("blank");
        let out = dir.file("out.xlsx");
        let mut blank = xlsx_ops::Plan::default();
        for p in [None, Some(&mut blank)] {
            let res = run(p, &to(&out)).unwrap();
            let got = std::fs::read(&out).unwrap();
            assert!(got == template().unwrap());
            assert!(res.base.is_empty() && !res.dry_run);
            assert_eq!((res.new_base, &res.saved), (cli::hash(&got), &out));
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&out).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o644, "not the temporary file's mode");
            }
        }
    }

    #[test]
    fn a_dry_run_writes_nothing() {
        let dir = Dir::new("dry");
        let out = dir.file("out.xlsx");
        let res = run(
            None,
            &Options {
                dry_run: true,
                ..to(&out)
            },
        )
        .unwrap();
        assert!(
            res.dry_run && res.base.is_empty() && res.new_base.is_empty() && res.saved.is_empty()
        );
        assert!(!Path::new(&out).exists());
    }

    #[test]
    fn an_output_that_cannot_be_written_is_an_error() {
        let dir = Dir::new("missing");
        assert!(run(None, &to(&dir.file("no/such.xlsx"))).is_err());
    }
}
