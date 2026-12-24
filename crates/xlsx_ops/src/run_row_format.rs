use crate::*;
use gostd::strconv;
use std::rc::Rc;
use xlsx_edit::AttrEdit;

/// RowFormat is row.format.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct RowFormat {
    #[tag(json = "at", doc = "The rows: Budget!5:7.")]
    pub at: RowsAddress,
    #[tag(json = "height", type = "length", doc = "Row height, 0 to 409 points.")]
    pub height: Option<f64>,
    #[tag(json = "hidden", doc = "Hide (true) or show (false) the rows.")]
    pub hidden: Option<bool>,
}

impl Spec for RowFormat {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        RowFormat::run(self, env)
    }
}

/// opRowFormat is row.format's entry in the operation table.
pub(crate) fn op_row_format() -> OpDef {
    let op = new_op::<RowFormat>(
        "row.format",
        "Sets the height of rows (points, as read --detail styles shows them) or hides or shows them.",
    );
    OpDef {
        rules: row_format_rules(),
        ..op
    }
}

impl RowFormat {
    /// Run (chunk G6) edits each row's start tag (Sheet.SetRowAttrs): height
    /// is ht with customHeight="1"; hidden is hidden="1" (false removes it).
    /// A row the sheet does not hold is created empty. A value the row
    /// already has (rowHolds) is not written again, so a row that has them
    /// all keeps its bytes. Changed: the rows, when one changed.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let set = |name: &str, value: String| AttrEdit {
            name: name.into(),
            value,
            ..AttrEdit::default()
        };
        let s = env.sheet(&self.at.sheet, "at")?;
        let mut changed = false;
        for row in self.at.from..=self.at.to {
            let have = s
                .row_attrs(row)
                .map_err(|e| from_edit(e, "at"))?
                .unwrap_or_default();
            let mut attrs = Vec::new();
            if let Some(h) = self
                .height
                .filter(|h| !row_holds(&have, "ht", "customHeight", *h))
            {
                attrs.push(set("ht", strconv::format_float(h, 'f', -1, 64)));
                attrs.push(set("customHeight", "1".into()));
            }
            if let Some(hidden) = self
                .hidden
                .filter(|h| xlsx_sml::is_true(attr_value(&have, "hidden")) != *h)
            {
                attrs.push(AttrEdit {
                    remove: !hidden,
                    ..set("hidden", "1".into())
                });
            }
            if !attrs.is_empty() {
                changed = true;
                s.set_row_attrs(row, &attrs)
                    .map_err(|e| from_edit(e, "at"))?;
            }
        }
        if changed {
            let run = [self.at.from, self.at.to];
            env.changed_lines(&s.name(), Lines::Rows, run, xlsx_model::Shows::SIZES);
        }
        Ok(())
    }
}

/// rowHolds reports whether row attributes have already the number v in
/// attribute num (equal as a number) with the flag attribute true.
pub(crate) fn row_holds(attrs: &[AttrEdit], num: &str, flag: &str, v: f64) -> bool {
    strconv::parse_float(attr_value(attrs, num), 64).is_ok_and(|f| f == v)
        && xlsx_sml::is_true(attr_value(attrs, flag))
}

/// attrValue returns the value of attribute name in attrs, "" when it
/// has none.
pub(crate) fn attr_value<'a>(attrs: &'a [AttrEdit], name: &str) -> &'a str {
    attrs
        .iter()
        .find(|a| a.name == name)
        .map_or("", |a| &a.value)
}
