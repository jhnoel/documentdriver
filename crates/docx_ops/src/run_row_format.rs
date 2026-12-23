use crate::*;
use std::rc::Rc;
use std::sync::LazyLock;

/// FormatRow is row.format (docxdriver's format_row).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct FormatRow {
    #[tag(
        json = "at",
        doc = "The row, table:1/row:2 (counting from 1), or $name/row:2."
    )]
    pub at: String,
    #[tag(
        json = "height",
        default_ = "null",
        doc = "The height height_rule speaks of, 0 to 1584."
    )]
    pub height: Option<Points>,
    #[tag(
        json = "height_rule",
        default_ = "null",
        enum_ = "auto,at_least=atLeast,exact",
        schema = "w:ST_HeightRule",
        doc = "auto: as high as the content; at_least: height or more; exact: height, whatever the content."
    )]
    pub height_rule: Option<String>,
    #[tag(
        json = "repeating_header",
        default_ = "null",
        doc = "The row is repeated at the top of each page (with the rows above it)."
    )]
    pub repeating_header: Option<bool>,
    #[tag(
        json = "allow_split",
        default_ = "null",
        doc = "The row may break across pages."
    )]
    pub allow_split: Option<bool>,
    #[tag(
        json = "clear",
        default_ = "[]",
        enum_ = "height,height_rule,repeating_header,allow_split",
        doc = "Properties to remove from the row."
    )]
    pub clear: Vec<String>,
}

impl Spec for FormatRow {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opRowFormat is row.format's entry in the operation table.
pub(crate) fn op_row_format() -> OpDef {
    OpDef {
        name: "row.format".into(),
        new: Some(Rc::new(|| Box::new(FormatRow::default()))),
        rules: format_row_rules(),
        ..Default::default()
    }
}

/// rowClears are the row properties clear removes, by field.
pub(crate) static ROW_CLEARS: LazyLock<std::collections::BTreeMap<String, String>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("allow_split".into(), "cantSplit".into()),
            ("height".into(), "trHeight".into()),
            ("repeating_header".into(), "tblHeader".into()),
        ])
    });

impl FormatRow {
    /// Run formats a row (tables.rs format_row): its height and height rule,
    /// whether it repeats as a header and whether it may break across pages,
    /// recorded as a w:trPrChange; direct mode accepts it. A row with a
    /// pending property change is refused, and so is a row another author's
    /// pending insertion or deletion marks, in both modes (docxdriver refuses
    /// it only when tracking).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let t = env.resolve_table(&self.at)?;
        let tr = match t.row {
            Some(tr) if t.cell.is_none() => tr,
            _ => {
                return Err(reject(
                    "not_found",
                    "at",
                    format!("{} does not name a row", self.at),
                ));
            }
        };
        let tr_pr = docx_model::child_w(tr, "trPr");
        if pending_record(tr_pr, "trPrChange") {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "{} has a pending property change (w:trPrChange); accept or reject it first",
                    self.at
                ),
            ));
        }
        if let Some(m) = docx_model::row_revision(tr)
            && docx_model::attr_or(m, "author") != env.author
        {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "{} has another author's pending row {}; accept or reject it first",
                    self.at,
                    m.local()
                ),
            ));
        }
        let f = &*self;
        if tr_pr.is_none()
            && f.height.is_none()
            && f.height_rule.is_none()
            && f.repeating_header.is_none()
            && f.allow_split.is_none()
        {
            return Ok(());
        }
        let (main, _) = env.main()?;
        let h = env.work().target(&main, &self.at, tr);
        let (tr_pr, created) = ensure_bag(&h, tr, "trPr")?;
        let w = PropWriter {
            h: h.clone(),
            bag: Some(tr_pr),
        };
        env.reviser().property(&h, tr_pr, &mut || {
            if let Some(height) = f.height {
                let n = w.ensure(tr_pr, "trHeight")?;
                w.twips_attr(n, "val", height.0, "height")?;
            }
            if let Some(rule) = &f.height_rule {
                let n = w.ensure(tr_pr, "trHeight")?;
                if docx_model::attr(n, "val").is_none() {
                    w.set(n, "val", "0")?;
                }
                w.set(
                    n,
                    "hRule",
                    if rule == "at_least" { "atLeast" } else { rule },
                )?;
            }
            if let Some(on) = f.repeating_header {
                w.on_off("tblHeader", on)?;
            }
            if let Some(allow) = f.allow_split {
                w.on_off("cantSplit", !allow)?;
            }
            w.clears(&f.clear, &ROW_CLEARS)?;
            for _ in f.clear.iter().filter(|c| *c == "height_rule") {
                if let Some(n) = docx_model::child_w(tr_pr, "trHeight") {
                    w.unset(n, "hRule")?;
                }
            }
            Ok(())
        })?;
        drop_if_empty(&h, tr_pr, created)
    }
}
