use crate::*;
use std::rc::Rc;

/// RangeSetValidation is range.set_validation. Its fields are those of
/// an entry of read's validations.
#[derive(Clone, Default, godrive::Plan)]
pub struct RangeSetValidation {
    #[tag(
        json = "at",
        doc = "The cells the validation covers: Budget!A2:A10, or several areas with the sheet once, Budget!A2:A10 C2 (as read lists it in validations). Whole rows or columns are stored as their cells: Budget!A:A is Budget!A1:A1048576."
    )]
    pub at: SqrefAddress,
    #[tag(
        json = "type",
        doc = "none (any value, for an input message only), whole, decimal, list, date, time, text_length or custom.",
        enum_ = "none,whole,decimal,list,date,time,text_length,custom"
    )]
    pub type_: ValidationType,
    #[tag(
        json = "operator",
        doc = "For whole, decimal, date, time and text_length: between (the default when left out), not_between, equal, not_equal, less_than, less_than_or_equal, greater_than or greater_than_or_equal.",
        enum_ = "between,not_between,equal,not_equal,greater_than,less_than,greater_than_or_equal,less_than_or_equal"
    )]
    pub operator: Option<ValidationOperator>,
    #[tag(
        json = "formula1",
        doc = "= and a formula: the bound (=0, =Budget!$E$1), a list's source range (=$E$1:$E$4), or custom's test (=A2>B2). References are relative to the first cell of at.",
        chars = "xml"
    )]
    pub formula1: Option<String>,
    #[tag(
        json = "formula2",
        doc = "= and a formula: the upper bound, for between and not_between.",
        chars = "xml"
    )]
    pub formula2: Option<String>,
    #[tag(
        json = "items",
        plan = "optional",
        doc = "For a list, its choices, instead of formula1: [\"Yes\",\"No\"], stored as Excel stores a typed list."
    )]
    pub items: Option<Vec<String>>,
    #[tag(
        json = "allow_blank",
        doc = "true: an empty cell passes (Excel's Ignore blank). Left out: false."
    )]
    pub allow_blank: Option<bool>,
    #[tag(
        json = "show_drop_down",
        doc = "true HIDES a list's in-cell drop-down arrow (OOXML's showDropDown is inverted). Left out: false, the arrow is shown."
    )]
    pub show_drop_down: Option<bool>,
    #[tag(
        json = "show_input_message",
        doc = "true: the prompt is shown when the cell is selected. Left out: false."
    )]
    pub show_input_message: Option<bool>,
    #[tag(
        json = "show_error_message",
        doc = "true: an entry that fails is refused with the error alert. Left out: false, and Excel then accepts any entry."
    )]
    pub show_error_message: Option<bool>,
    #[tag(
        json = "prompt",
        doc = "The input message: {\"title\":..., \"text\":...}."
    )]
    pub prompt: Option<ValidationInput>,
    #[tag(
        json = "error",
        doc = "The error alert: {\"style\": stop, warning or information, \"title\":..., \"text\":...}."
    )]
    pub error: Option<ValidationError>,
}

/// ValidationInput is a data validation's input message.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ValidationInput {
    #[tag(json = "title", doc = "The message's title.")]
    pub title: Option<String>,
    #[tag(json = "text", short = "any", doc = "The message.")]
    pub text: Option<String>,
}

/// ValidationError is a data validation's error alert.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ValidationError {
    #[tag(
        json = "style",
        doc = "stop (the default when left out), warning or information.",
        enum_ = "stop,warning,information"
    )]
    pub style: Option<AlertStyle>,
    #[tag(json = "title", doc = "The alert's title.")]
    pub title: Option<String>,
    #[tag(json = "text", short = "any", doc = "The alert's message.")]
    pub text: Option<String>,
}

/// opRangeSetValidation is range.set_validation's entry in the operation table.
pub(crate) fn op_range_set_validation() -> OpDef {
    OpDef {
        rules: set_validation_rules(),
        refuses: vec![
            no("a range that cuts a data validation (one that covers cells inside and outside it)")
                .detail("the validation's range"),
            no("a range with cells of an extension-list (x14) data validation, which is read-only")
                .detail("its range"),
            no("replacing a data validation that holds markup the tool does not model")
                .detail("its range"),
            no("validations that cannot be read").unreadable(),
        ],
        ..new_op::<RangeSetValidation>(
            "range.set_validation",
            "Sets the data validation of one or more areas of a sheet, replacing the validations inside them. The cells' values are not changed or checked. An entry of read's validations sent back writes nothing.",
        )
    }
}

impl Spec for RangeSetValidation {
    /// Run writes one <dataValidation sqref=at> to the sheet's
    /// dataValidations element (created where the schema puts it, count kept
    /// right), replacing every validation whose areas lie inside at's
    /// (ValidationsInside); one crossing at is operation_failed. Writing the
    /// validation read shows (one validation with at's areas and the same
    /// values, SameValidation) is a no-op. A formula equal, as read shows it,
    /// to the stored formula of the validation at at's areas keeps its
    /// stored text; another is stored through formula.Store. When the one
    /// validation inside has at's areas, the attributes it has that a plan
    /// does not set (imeMode, xr:uid) are kept. Cells of an extension-list
    /// (x14) validation in at are operation_failed. Changed: each area.
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        let (xml, list) = sheet_validations(&s)?;
        let inside = validations_inside(&list.items, &s.name(), &a.areas, false)?;
        let old = inside
            .iter()
            .map(|&i| &list.items[i as usize])
            .find(|v| v.areas == a.areas);
        let spec = self.spec(old)?;
        if inside.len() == 1 && old.is_some_and(|v| same_validation(v, &a.areas, &spec)) {
            return Ok(());
        }
        x14_check(&s, &a.areas)?;
        let old = old.map(|v| (xml.as_str(), v.tag));
        let elem = validation_element(&s.prefix(), &spec, old, false)?;
        let wrapped = validation_element(&s.prefix(), &spec, old, true)?;
        let out = splice_validations(&xml, &list, &inside, &elem, &wrapped)?;
        s.set_element("dataValidations", &out)?;
        changed_areas(env, a, xlsx_model::Shows::VALIDATIONS);
        Ok(())
    }
}

impl RangeSetValidation {
    /// spec converts o to the stored values: enumerations as
    /// OOXML spells them, items through sheet.ListFormula, and each formula
    /// that is not old's as read shows it through formula.Store (old nil:
    /// every one). A formula that does not store is invalid_operation at
    /// its field (the rules already validate it).
    pub(crate) fn spec(
        &self,
        old: Option<&xlsx_sheet::Validation>,
    ) -> std::result::Result<ValidationSpec, gostd::Error> {
        let text = |s: &Option<String>| s.clone().unwrap_or_default();
        let mut spec = ValidationSpec {
            sqref: xlsx_sheet::sqref_text(&self.at.areas),
            type_: self.type_.stored().into(),
            operator: self
                .operator
                .as_ref()
                .map(|o| o.stored().into())
                .unwrap_or_default(),
            allow_blank: deref_bool(self.allow_blank),
            show_drop_down: deref_bool(self.show_drop_down),
            show_input_message: deref_bool(self.show_input_message),
            show_error_message: deref_bool(self.show_error_message),
            ..ValidationSpec::default()
        };
        if let Some(p) = &self.prompt {
            (spec.prompt_title, spec.prompt) = (text(&p.title), text(&p.text));
        }
        if let Some(e) = &self.error {
            spec.error_style = e
                .style
                .as_ref()
                .map(|s| s.stored().into())
                .unwrap_or_default();
            (spec.error_title, spec.error) = (text(&e.title), text(&e.text));
        }
        let (was1, was2) = old.map_or(("", ""), |v| (&v.formula1, &v.formula2));
        spec.formula1 = match &self.items {
            Some(items) => xlsx_sheet::list_formula(items).unwrap_or_default(),
            None => store_validation_formula(self.formula1.as_deref(), was1, "formula1")?,
        };
        spec.formula2 = store_validation_formula(self.formula2.as_deref(), was2, "formula2")?;
        Ok(spec)
    }
}

/// storeValidationFormula returns the stored text of formula f ("=" and
/// a formula; nil is ""): was, the stored text it replaces, when f is
/// "=" and formula.Display of it (a formula read showed is kept as it
/// is, even one Store would write differently), else formula.Store of
/// f's body.
pub(crate) fn store_validation_formula(
    f: Option<&str>,
    was: &str,
    field: &str,
) -> std::result::Result<String, gostd::Error> {
    let Some(f) = f else {
        return Ok(String::new());
    };
    let body = f.strip_prefix('=').unwrap_or_default();
    if !was.is_empty() && f.starts_with('=') && body == xlsx_formula::display(was) {
        return Ok(was.to_string());
    }
    if body.is_empty() {
        return Err(refuse(
            cli::CODE_INVALID_OPERATION,
            field,
            format!("{field} must be = and a formula"),
        )
        .into());
    }
    xlsx_formula::store(body)
        .and_then(|stored| xlsx_formula::validate(&stored).map(|()| stored))
        .map_err(|err| {
            refuse(
                cli::CODE_INVALID_OPERATION,
                field,
                format!("{field} cannot be stored: {err}"),
            )
            .into()
        })
}

/// sheetValidations returns s's dataValidations element as it stands
/// ("" for none) and its validations. One that sheet.ReadValidations
/// cannot read (two elements, a child other than dataValidation, a
/// validation without sqref) makes the op's target unreadable.
pub(crate) fn sheet_validations(
    s: &xlsx_edit::Sheet,
) -> std::result::Result<(String, xlsx_sheet::ValidationList), gostd::Error> {
    let xml = s
        .element("dataValidations")
        .map_err(|err| from_edit(err, "at"))?
        .unwrap_or_default();
    if xml.is_empty() {
        return Ok(Default::default());
    }
    let list = xlsx_sheet::read_validations(&xml).map_err(|err| {
        let msg = format!(
            "{} data validations cannot be edited safely",
            xlsx_model::sheet_id(&s.name())
        );
        Rejection {
            detail: err.to_string(),
            ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
        }
    })?;
    Ok((xml, list))
}

/// x14Check refuses at when an extension-list (x14) data validation of
/// s has a cell in it (X14Meets).
pub(crate) fn x14_check(
    s: &xlsx_edit::Sheet,
    at: &[xlsx_sheet::SheetBox],
) -> std::result::Result<(), gostd::Error> {
    x14_check_of(s, at, xlsx_sheet::x14_validation_sqrefs, "data validation")
}

/// x14CheckOf refuses at when an extension-list (x14) entry of s that
/// sqrefs lists (sheet.X14ValidationSqrefs,
/// sheet.X14ConditionalFormatSqrefs) has a cell in it (X14Meets; what
/// names the entries). An extension list that cannot be lexed makes the
/// target unreadable.
pub(crate) fn x14_check_of(
    s: &xlsx_edit::Sheet,
    at: &[xlsx_sheet::SheetBox],
    sqrefs: fn(&str) -> std::result::Result<Vec<String>, gostd::Error>,
    what: &str,
) -> std::result::Result<(), gostd::Error> {
    let ext = s
        .element("extLst")
        .map_err(|err| from_edit(err, "at"))?
        .unwrap_or_default();
    if ext.is_empty() {
        return Ok(());
    }
    let list = sqrefs(&ext).map_err(|err| {
        let msg = format!(
            "{} extension list cannot be read",
            xlsx_model::sheet_id(&s.name())
        );
        Rejection {
            detail: err.to_string(),
            ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
        }
    })?;
    x14_meets(&list, &s.name(), at, what)
}

/// changedAreas reports each area of a as changed in shows.
pub(crate) fn changed_areas(env: &Env, a: &SqrefAddress, shows: xlsx_model::Shows) {
    for b in &a.areas {
        env.changed_facts(&a.sheet, [b.r1, b.c1, b.r2, b.c2], shows);
    }
}

/// derefBool returns p's value, or false for None.
pub(crate) fn deref_bool(p: Option<bool>) -> bool {
    p.unwrap_or(false)
}
