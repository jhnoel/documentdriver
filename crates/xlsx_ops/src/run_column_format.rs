use crate::*;
use std::rc::Rc;

/// ColumnFormat is column.format.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct ColumnFormat {
    #[tag(json = "at", doc = "The columns: Budget!C:E.")]
    pub at: ColsAddress,
    #[tag(json = "width", doc = "Column width in characters, 0 to 255.")]
    pub width: Option<f64>,
    #[tag(json = "hidden", doc = "Hide (true) or show (false) the columns.")]
    pub hidden: Option<bool>,
}

impl Spec for ColumnFormat {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        ColumnFormat::run(self, env)
    }
}

/// opColumnFormat is column.format's entry in the operation table.
pub(crate) fn op_column_format() -> OpDef {
    let op = new_op::<ColumnFormat>(
        "column.format",
        "Sets the width of columns (Excel character widths, as read --detail styles shows them) or hides or shows them.",
    );
    OpDef {
        rules: column_format_rules(),
        ..op
    }
}

impl ColumnFormat {
    /// Run (chunk G7) rewrites the sheet's cols element (Sheet.Element,
    /// SetElement): the col runs covering the columns are split at the
    /// range's ends so that the columns have runs of their own, which get
    /// width with customWidth="1" or hidden (a run that already has
    /// them is kept whole, and nothing is written when no column changes); other runs and their attributes
    /// are kept as they are; a missing cols element is created. Runs stay
    /// sorted and disjoint. Changed: the columns.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let s = env.sheet(&self.at.sheet, "at")?;
        let orig = s.element("cols")?.unwrap_or_default();
        let cols = set_columns(
            &orig,
            &s.prefix(),
            self.at.from,
            self.at.to,
            self.width,
            self.hidden,
            None,
        )
        .map_err(|err| cols_refusal(&s, err))?;
        if cols == orig {
            return Ok(()); // unchanged: the columns already have the values
        }
        s.set_element("cols", &cols)?;
        let run = [self.at.from, self.at.to];
        env.changed_lines(&s.name(), Lines::Columns, run, xlsx_model::Shows::SIZES);
        Ok(())
    }
}
