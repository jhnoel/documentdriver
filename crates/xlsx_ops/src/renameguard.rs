use crate::*;
use gostd::fmt::q;
use gostd::strings::equal_fold;
use gostd::{Error, Result};
use ooxml_tree::{ScanNode, ScanStack};

/// RenameParts are the texts RenameGuard reads (the glue fills them with
/// Workspace.PartText): every chart, chartEx, pivot cache definition,
/// external link, drawing, form control (ctrlProp) and VML part of the
/// workbook. A drawing's hyperlinks are not guarded: the rename rewrites
/// them (RenameDrawingLinks).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RenameParts {
    pub charts: Vec<String>,
    pub chart_exs: Vec<String>,
    pub pivot_caches: Vec<String>,
    pub external_links: Vec<String>,
    pub drawings: Vec<String>,
    pub ctrl_props: Vec<String>,
    pub vmls: Vec<String>,
}

/// RenameGuard refuses renaming sheet old when a construct on
/// renameRefuses names it: a chart's <c:f> or a chartEx's <cx:f> whose
/// formula references old (namesSheet); a pivot cache whose
/// worksheetSource@sheet is old; an external link whose sheetNames list
/// old; a drawing shape's textlink, a form control's fmlaLink, fmlaRange, fmlaGroup or fmlaTxbx (ctrlProp
/// attributes, or the x:Fmla* elements of a legacy VML control) that
/// references old. Each refusal is a Rejection, operation_failed at at,
/// detail naming the construct and its part. A part that does not scan
/// refuses too (what it names is unknown). Nothing naming old is
/// never a refusal.
pub fn rename_guard(p: &RenameParts, old: &str) -> Result<()> {
    guard_group(&p.charts, "chart", "chart", old)?;
    guard_group(&p.chart_exs, "chart", "chartEx", old)?;
    guard_group(&p.pivot_caches, "pivot cache", "pivot cache", old)?;
    guard_group(&p.external_links, "external link", "external link", old)?;
    guard_group(&p.drawings, "drawing", "drawing (a shape's text link)", old)?;
    guard_group(
        &p.ctrl_props,
        "form control",
        "form control (ctrlProp)",
        old,
    )?;
    for (i, src) in p.vmls.iter().enumerate() {
        guard_verdict(
            vml_names_sheet(src, old),
            "legacy form control (VML)",
            i,
            old,
        )?;
    }
    Ok(())
}

/// guard_group is RenameGuard over one group of parts, scanned as kind
/// and called label in the refusal.
pub(crate) fn guard_group(
    parts: &[String],
    kind: &'static str,
    label: &str,
    old: &str,
) -> Result<()> {
    for (i, src) in parts.iter().enumerate() {
        let mut v = RenameGuardVisitor {
            ns: ScanStack::default(),
            kind,
            old,
            depth: 0,
            formula_depth: 0,
            names_depth: 0,
            text: String::new(),
            found: false,
        };
        let scanned = ooxml_tree::scan_borrowed(src, &mut v);
        guard_verdict(scanned.map(|()| v.found), label, i, old)?;
    }
    Ok(())
}

/// guard_verdict is the refusal for the i-th part called label: it names
/// sheet old (found), or could not be read.
fn guard_verdict(found: Result<bool>, label: &str, i: usize, old: &str) -> Result<()> {
    let (n, old) = (i + 1, q(old));
    match found {
        Ok(false) => Ok(()),
        Ok(true) => Err(rename_refused(format!(
            "{label} part {n} names sheet {old}"
        ))),
        Err(_) => Err(rename_unreadable(format!(
            "{label} part {n} cannot be read, so whether it names sheet {old} is unknown"
        ))),
    }
}

/// The operation_failed Rejection at at of a sheet rename, detail the
/// construct that refuses it.
pub(crate) fn rename_refused(detail: impl Into<String>) -> Error {
    refusal_at(cli::CODE_OPERATION_FAILED, "sheet rename refused", detail)
}

/// The unreadable_target Rejection of a sheet rename: detail says what the
/// workbook holds that cannot be read, so whether it names the sheet is
/// unknown.
pub(crate) fn rename_unreadable(detail: impl Into<String>) -> Error {
    refusal_at(cli::CODE_UNREADABLE_TARGET, "sheet rename refused", detail)
}

/// vmlNamesSheet reports whether a VML part's x:Fmla* elements (the
/// formulas of a legacy form control: FmlaLink, FmlaRange, FmlaGroup,
/// FmlaTxbx, FmlaMacro) reference sheet old. VML as Excel writes it is
/// not well-formed XML (unclosed <br>), so it is walked as xmlscan
/// tokens, not as a tree: the text right after a Fmla* start tag is the
/// formula.
pub(crate) fn vml_names_sheet(src: &str, old: &str) -> Result<bool> {
    use ooxml_xmlscan::Kind;
    let mut fmla = false;
    let mut i = 0;
    while i < src.len() as i64 {
        let t = ooxml_xmlscan::next(src, i)?;
        if t.kind == Kind::Text
            && fmla
            && names_sheet(
                &ooxml_xmlscan::decode_text(&src[t.start as usize..t.end as usize]),
                old,
            )
        {
            return Ok(true);
        }
        fmla = t.kind == Kind::StartTag && t.local(src).starts_with("Fmla");
        i = t.end;
    }
    Ok(false)
}

/// namesSheet reports whether formula text f references sheet old
/// (ignoring case) in a reference, a name or a function prefix of this
/// workbook, either end of a 3-D span included.
pub(crate) fn names_sheet(f: &str, old: &str) -> bool {
    use xlsx_formula::Kind;
    xlsx_formula::lex(f)
        .iter()
        .filter(|t| matches!(t.kind, Kind::Ref | Kind::Name | Kind::Func))
        .any(|t| {
            xlsx_formula::split_qualified(t.text).is_some_and(|(p, _)| {
                !p.has_book
                    && (equal_fold(&p.first, old) || !p.last.is_empty() && equal_fold(&p.last, old))
            })
        })
}

/// formControlAttrs are the formControlPr attributes that hold formulas.
pub(crate) static FORM_CONTROL_ATTRS: &[&str] = &["fmlaLink", "fmlaRange", "fmlaGroup", "fmlaTxbx"];

/// renameGuardVisitor scans one part of a RenameGuard group (kind says
/// which) for a construct naming sheet old.
pub(crate) struct RenameGuardVisitor<'a> {
    pub(crate) ns: ScanStack<'a>,
    pub(crate) kind: &'static str,
    pub(crate) old: &'a str,
    pub(crate) depth: i64,
    pub(crate) formula_depth: i64,
    pub(crate) names_depth: i64,
    pub(crate) text: String,
    pub(crate) found: bool,
}

impl<'n> ooxml_tree::ScanVisitor<'n> for RenameGuardVisitor<'n> {
    /// Start tracks nesting and notes references to the old sheet name.
    fn start(&mut self, n: ScanNode<'n>) -> Result<()> {
        self.depth += 1;
        self.ns.push(n);
        let old = self.old;
        let is_old = |attr: &str| n.attr(attr).is_some_and(|v| equal_fold(&v, old));
        let names_old = |attr: &str| n.attr(attr).is_some_and(|v| names_sheet(&v, old));
        match (self.kind, n.local()) {
            ("chart", "f" | "nf" | "sqref") if self.formula_depth == 0 => {
                self.formula_depth = self.depth;
                self.text.clear();
            }
            ("pivot cache", _) if xlsx_sml::pivot_source(&self.ns, n) => {
                self.found = self.found || is_old("sheet")
            }
            ("drawing", "sp") => self.found = self.found || names_old("textlink"),
            ("form control", "formControlPr") => {
                self.found = self.found || FORM_CONTROL_ATTRS.iter().any(|a| names_old(a))
            }
            ("external link", "sheetNames") => self.names_depth = self.depth,
            ("external link", "sheetName") if self.names_depth > 0 => {
                self.found = self.found || is_old("val")
            }
            _ => {}
        }
        Ok(())
    }

    /// End checks completed chart formulas for the old sheet name and unwinds nesting.
    fn end(&mut self, _: ScanNode<'n>) -> Result<()> {
        if self.formula_depth == self.depth {
            self.found = self.found || names_sheet(&self.text, self.old);
            self.formula_depth = 0;
        }
        if self.names_depth == self.depth {
            self.names_depth = 0;
        }
        self.depth -= 1;
        self.ns.pop();
        Ok(())
    }

    /// Leaf appends text inside a chart formula to the visitor's buffer.
    fn leaf(&mut self, n: ScanNode<'n>) -> Result<()> {
        if self.formula_depth > 0 {
            self.text.push_str(&n.data());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detail(p: RenameParts, old: &str) -> Option<String> {
        rename_guard(&p, old).err().map(|e| {
            e.with_as(|r: &Rejection| {
                let code = match r.detail.contains("cannot be read") {
                    true => cli::CODE_UNREADABLE_TARGET,
                    false => cli::CODE_OPERATION_FAILED,
                };
                assert_eq!((r.code.as_str(), r.field.as_str()), (code, "at"));
                r.detail.clone()
            })
            .expect("a Rejection")
        })
    }

    #[test]
    fn guards() {
        let one = |s: &str| vec![s.to_string()];
        let d = RenameParts::default;
        for (what, parts, want) in [
            (
                "quoted chart",
                RenameParts {
                    charts: one("<chart><f>'Q1 Budget'!$A$1</f></chart>"),
                    ..d()
                },
                true,
            ),
            (
                "chart string",
                RenameParts {
                    charts: one(r#"<chart><f>"Q1 Budget!A1"</f></chart>"#),
                    ..d()
                },
                false,
            ),
            (
                "external workbook",
                RenameParts {
                    charts: one("<chart><f>'[Book]Q1 Budget'!A1</f></chart>"),
                    ..d()
                },
                false,
            ),
            (
                "pivot entity",
                RenameParts {
                    pivot_caches: one(r#"<pivot><worksheetSource sheet="Q1&#32;Budget"/></pivot>"#),
                    ..d()
                },
                true,
            ),
            (
                "external sheet",
                RenameParts {
                    external_links: one(
                        r#"<externalLink><sheetNames><sheetName val="Q1 Budget"/></sheetNames></externalLink>"#,
                    ),
                    ..d()
                },
                true,
            ),
            (
                "unrelated sheet",
                RenameParts {
                    external_links: one(
                        r#"<externalLink><sheetName val="Q1 Budget"/></externalLink>"#,
                    ),
                    ..d()
                },
                false,
            ),
            (
                "VML control",
                RenameParts {
                    vmls: one("<xml><br><x:FmlaLink>'Q1 Budget'!$A$1</x:FmlaLink></xml>"),
                    ..d()
                },
                true,
            ),
        ] {
            assert_eq!(detail(parts, "q1 budget").is_some(), want, "{what}");
        }
        assert_eq!(
            detail(
                RenameParts {
                    charts: one("<chart>"),
                    ..d()
                },
                "x"
            )
            .as_deref(),
            Some(r#"chart part 1 cannot be read, so whether it names sheet "x" is unknown"#)
        );
    }
}
