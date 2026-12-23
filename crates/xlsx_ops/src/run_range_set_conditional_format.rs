use crate::*;
use std::rc::Rc;
use xlsx_sheet::{CFBlock, CFRule};

/// RangeSetConditionalFormat is range.set_conditional_format. Its fields
/// are those of an entry of read's conditional_formats.
#[derive(Clone, Default, godrive::Plan)]
pub struct RangeSetConditionalFormat {
    #[tag(
        json = "at",
        doc = "The cells the conditional format covers: Budget!B2:B20, or several areas with the sheet once, Budget!B2:B20 D2 (as read lists it in conditional_formats)."
    )]
    pub at: SqrefAddress,
    #[tag(
        json = "rules",
        doc = "The rules, in order, as read lists them: [{\"type\":\"cell_is\",\"operator\":\"greater_than\",\"formulas\":[\"=100\"],\"dxf\":{\"fill\":\"#FFC7CE\",\"color\":\"#9C0006\"}}]. A rule has type (cell_is, expression, contains_text, not_contains_text, begins_with, ends_with, contains_blanks, not_contains_blanks, top10, above_average, duplicate_values, unique_values), and as its type takes them operator (cell_is), formulas (= and a formula: cell_is's one or two values, expression's test, relative to the top-left cell of at), text (the text rules, matched without regard to case), rank, percent, bottom (top10), above_average (false: below), equal_average, std_dev (above_average); and priority (unique on the sheet, 1 first; left out: the replaced rule's at the same place, else after the sheet's last), dxf ({bold, italic, underline, color, fill, border, border_color} as range.format takes them; false turns a font property off), stop_if_true."
    )]
    pub rules: Vec<CondRule>,
}

/// CondRule is one rule of a conditional format.
#[derive(Clone, Default, godrive::Plan)]
pub struct CondRule {
    #[tag(
        json = "type",
        doc = "cell_is, expression, contains_text, not_contains_text, begins_with, ends_with, contains_blanks, not_contains_blanks, top10, above_average, duplicate_values or unique_values (color_scale, data_bar, icon_set, time_period, contains_errors and not_contains_errors are read-only).",
        enum_ = "cell_is,expression,contains_text,not_contains_text,begins_with,ends_with,contains_blanks,not_contains_blanks,top10,above_average,duplicate_values,unique_values"
    )]
    pub type_: CondType,
    #[tag(
        json = "priority",
        doc = "The rule's precedence on the sheet, 1 first; unique on the sheet. It names the conditional format read lists it in: a priority of a rule of one block at the same areas replaces that block alone. Left out: the replaced rule's at the same place in the same areas, else after the sheet's last."
    )]
    pub priority: Option<i64>,
    #[tag(
        json = "operator",
        doc = "For cell_is: less_than, less_than_or_equal, equal, not_equal, greater_than_or_equal, greater_than, between or not_between.",
        enum_ = "less_than,less_than_or_equal,equal,not_equal,greater_than_or_equal,greater_than,between,not_between"
    )]
    pub operator: Option<CondOperator>,
    #[tag(
        json = "formulas",
        plan = "optional",
        doc = "= and a formula: cell_is's value (two for between and not_between), expression's test (=$A2>B2). References are relative to the top-left cell of at.",
        chars = "xml"
    )]
    pub formulas: Vec<String>,
    #[tag(
        json = "text",
        doc = "For contains_text, not_contains_text, begins_with and ends_with: the text, matched without regard to case."
    )]
    pub text: Option<String>,
    #[tag(
        json = "rank",
        doc = "For top10: how many items (1 to 1000), or with percent the percentage (1 to 100)."
    )]
    pub rank: Option<i64>,
    #[tag(json = "percent", doc = "For top10: rank is a percentage.")]
    pub percent: Option<bool>,
    #[tag(json = "bottom", doc = "For top10: the lowest instead of the highest.")]
    pub bottom: Option<bool>,
    #[tag(
        json = "above_average",
        doc = "For above_average: false selects the values below the average. Left out: above."
    )]
    pub above_average: Option<bool>,
    #[tag(
        json = "equal_average",
        doc = "For above_average: the average itself is included."
    )]
    pub equal_average: Option<bool>,
    #[tag(
        json = "std_dev",
        doc = "For above_average: 1 to 3 standard deviations above (or below) the average."
    )]
    pub std_dev: Option<i64>,
    #[tag(
        json = "dxf",
        doc = "The format the rule applies: {\"bold\", \"italic\", \"underline\", \"color\", \"fill\", \"border\", \"border_color\"} as range.format takes them; false turns a font property off."
    )]
    pub dxf: Option<CondDxf>,
    #[tag(
        json = "stop_if_true",
        doc = "true: rules after this one are not applied to a cell it matches."
    )]
    pub stop_if_true: Option<bool>,
}

/// CondDxf is a rule's differential format: range.format's font, fill
/// and border fields.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CondDxf {
    #[tag(json = "bold", doc = "Bold on (true) or off (false).")]
    pub bold: Option<bool>,
    #[tag(json = "italic", doc = "Italic on or off.")]
    pub italic: Option<bool>,
    #[tag(json = "underline", doc = "Single underline on or off.")]
    pub underline: Option<bool>,
    #[tag(json = "color", doc = "Font colour: #RRGGBB, RRGGBB or #RGB.")]
    pub color: Option<cli::Rgb>,
    #[tag(json = "fill", doc = "Solid fill colour: #RRGGBB, RRGGBB or #RGB.")]
    pub fill: Option<cli::Rgb>,
    #[tag(
        json = "border",
        doc = "Line style of all four edges (thin, medium, dashed, ...).",
        enum_ = "thin,medium,dashed,dotted,thick,double,hair,medium_dashed,dash_dot,medium_dash_dot,dash_dot_dot,medium_dash_dot_dot,slant_dash_dot"
    )]
    pub border: Option<Border>,
    #[tag(
        json = "border_color",
        doc = "Edge colour, #RRGGBB, RRGGBB or #RGB; with border."
    )]
    pub border_color: Option<cli::Rgb>,
}

/// opRangeSetConditionalFormat is range.set_conditional_format's entry
/// in the operation table.
pub(crate) fn op_range_set_conditional_format() -> OpDef {
    OpDef {
        rules: set_cond_format_rules(),
        refuses: vec![
        no("a range that cuts a conditional format (one that covers cells inside and outside it)").detail("the conditional format's range"),
        no("a range with cells of an extension-list (x14) conditional format, which is read-only").detail("its range"),
        no("replacing a rule that is read-only (a color scale, data bar or icon set, or one holding markup the tool does not model) or a pivot table's conditional format").detail("its range"),
        no("a priority another rule on the sheet has").at("rules[i].priority"),
        no("priorities of several conditional formats at the same areas (several blocks read lists there), unless the rules are one of them as it is").at("rules").detail("the range"),
        no("a changed rule with a formula, a number of formulas or a priority the rules above do not allow (one kept as read shows it may have them)").code(cli::CODE_INVALID_OPERATION).at("rules"),
        no("a dxf in a workbook without styles, or whose dxfs cannot be read").unreadable().at("rules[i].dxf"),
        no("conditional formats that cannot be read").unreadable(),
    ],
        ..new_op::<RangeSetConditionalFormat>(
            "range.set_conditional_format",
            "Sets the conditional format of one or more areas of a sheet, replacing the conditional formats inside them; rules giving the priorities of one conditional format read lists at the same areas replace that one alone. Cell values and cell formats are not changed. An entry of read's conditional_formats sent back writes nothing.",
        )
    }
}

impl Spec for RangeSetConditionalFormat {
    /// Run writes one <conditionalFormatting sqref=at> holding the plan's
    /// rules. An entry whose rules give a priority of a rule of exactly one
    /// block at at's areas (NamedCondBlocks: read shows each rule's
    /// priority, so an entry read lists names its block) replaces that
    /// block alone, where it is; every other block, at the same areas,
    /// inside at or crossing it, stays as it is. Otherwise it replaces every
    /// block whose areas lie inside at's (CondFormatsInside; one crossing at
    /// is operation_failed), placed where the first replaced one was (or
    /// after the sheet's last). Several blocks named is operation_failed at
    /// rules, unless the entry is one of them as it is. A rule that shows as
    /// the rule at the same place of the replaced block at at's areas
    /// (sheet.SameRuleView, the same priority when given and the same dxf as
    /// cellfmt.OfDxf shows it) keeps its bytes; when every rule does and no
    /// other block is replaced, nothing is written. A kept rule is not held
    /// to the bounds the op sets on a new one (unkeptBounds,
    /// unkeptPriorities), so what read shows of a stored rule is taken back.
    /// A new rule's dxf is a dxfs entry with its bytes (reused when one
    /// exists); its formulas are stored through formula.Store unless equal,
    /// as read shows them, to the replaced rule's; a text or blank rule's
    /// formula is the one Excel stores for it (sheet.RuleFormula).
    /// Priorities: AssignPriorities. Changed: each area.
    fn run(&self, env: &Rc<Env>) -> gostd::Result<()> {
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        let (xml, blocks) = sheet_cond_formats(&s)?;
        let mut dx = DxfLookup::new(env);
        let (row, col) = xlsx_sheet::top_left(&a.areas);
        let named = named_cond_blocks(&blocks, &a.areas, &self.given_priorities());
        let (inside, old) = match *named {
            [only] => {
                cond_block_replaceable(&blocks[only as usize], &s.name(), false)?;
                (named, Some(only))
            }
            [] => {
                let inside = cond_formats_inside(&blocks, &s.name(), &a.areas, false)?;
                let old = inside
                    .iter()
                    .copied()
                    .find(|&i| blocks[i as usize].areas == a.areas);
                (inside, old)
            }
            _ => {
                if named
                    .iter()
                    .any(|&i| self.kept_rules(&blocks[i as usize], row, col, &mut dx).1)
                {
                    return Ok(());
                }
                let msg = "the priorities name rules of several conditional formats at the range: give those of one block, as read lists it (range.delete_conditional_format removes them all)";
                return Err(Rejection {
                    detail: sqref_text(&s.name(), &a.areas),
                    ..refuse(cli::CODE_OPERATION_FAILED, "rules", msg)
                }
                .into());
            }
        };
        let old_block = old.map(|i| &blocks[i as usize]);
        let old_rules = old_block.map_or(&[][..], |b| &b.rules);
        let mut kept = vec![false; self.rules.len()];
        if let Some(b) = old_block {
            let all;
            (kept, all) = self.kept_rules(b, row, col, &mut dx);
            if all && inside.len() == 1 {
                return Ok(());
            }
        }
        self.unkept_bounds(&kept)?;
        x14_check_of(
            &s,
            &a.areas,
            xlsx_sheet::x14_conditional_format_sqrefs,
            "conditional format",
        )?;
        replaced_writable(&blocks, &inside, old, &kept, &s.name())?;
        let (mut given, mut own) = (
            Vec::with_capacity(self.rules.len()),
            Vec::with_capacity(self.rules.len()),
        );
        for (i, r) in self.rules.iter().enumerate() {
            let was = old_rules
                .get(i)
                .filter(|w| w.has_priority)
                .map(|w| w.priority);
            // A kept rule has a priority: read shows none without one.
            let g = if kept[i] { was } else { r.priority.or(was) };
            own.push(g.is_some() && g == was);
            given.push(g);
        }
        self.unkept_priorities(&own)?;
        let x14 = x14_priorities(&s)?;
        let priorities = assign_priorities(
            &given,
            &own,
            &rule_priorities(&blocks, &[], &x14),
            &rule_priorities(&blocks, &inside, &x14),
        )?;
        let mut rules = Vec::with_capacity(self.rules.len());
        for (i, r) in self.rules.iter().enumerate() {
            let was = old_rules.get(i);
            if let Some(w) = was.filter(|_| kept[i]) {
                rules.push(CondRuleSource {
                    kept: span(&xml, w.start, w.end).into(),
                    ..Default::default()
                });
                continue;
            }
            let old_dxf = was
                .filter(|w| {
                    w.has_dxf
                        && r.dxf
                            .as_ref()
                            .is_some_and(|d| dx.shown(w.dxf_id).key() == d.format().key())
                })
                .map(|w| w.dxf_id);
            let was = was.map_or(&[][..], |w| &w.formulas);
            let rule = r.stored(i, priorities[i], was, old_dxf, row, col, env)?;
            rules.push(CondRuleSource {
                rule,
                ..Default::default()
            });
        }
        let replaced = old_block.map(|b| (xml.as_str(), b.tag, b.end));
        let elem = cond_block_element(
            &s.prefix(),
            &xlsx_sheet::sqref_text(&a.areas),
            &rules,
            replaced,
        )?;
        let out = splice_cond_formats(&xml, &blocks, &inside, &elem)?;
        s.set_element("conditionalFormatting", &out)?;
        changed_areas(env, a, xlsx_model::Shows::CONDITIONAL_FORMATS);
        Ok(())
    }
}

impl RangeSetConditionalFormat {
    /// givenPriorities returns the priorities o's rules give, in order.
    pub(crate) fn given_priorities(&self) -> Vec<i64> {
        self.rules.iter().filter_map(|r| r.priority).collect()
    }

    /// keptRules reports, for each of o's rules, whether it keeps the rule
    /// at the same index of b, a block at o's areas whose top-left cell is
    /// (row, col) (CondRule.keeps), and whether o is b as it is: as many
    /// rules, each kept.
    pub(crate) fn kept_rules(
        &self,
        b: &CFBlock,
        row: i64,
        col: i64,
        dx: &mut DxfLookup,
    ) -> (Vec<bool>, bool) {
        let keeps = |(i, r): (usize, &CondRule)| {
            b.rules.get(i).is_some_and(|old| r.keeps(old, row, col, dx))
        };
        let kept: Vec<bool> = self.rules.iter().enumerate().map(keeps).collect();
        let all = b.rules.len() == self.rules.len() && kept.iter().all(|k| *k);
        (kept, all)
    }

    /// unkeptBounds refuses a rule the op writes (one not kept as stored)
    /// with a formula count its type and operator do not take, or a formula
    /// that is not = and a valid formula: invalid_operation at rules, as the
    /// rules checked without the document refuse what they can see. A kept
    /// rule is exempt: read shows a stored rule's formulas as they are
    /// (ClosedXML writes cell_is rules with extra formulas, some empty).
    pub(crate) fn unkept_bounds(&self, kept: &[bool]) -> gostd::Result<()> {
        for (r, _) in self.rules.iter().zip(kept).filter(|(_, kept)| !**kept) {
            if r.formulas.len() != formula_count(&r.type_, r.operator.as_deref()) {
                return Err(
                    refuse(cli::CODE_INVALID_OPERATION, "rules", MSG_COND_FORMULA_COUNT).into(),
                );
            }
            if r.formulas.iter().any(|f| !valid_refers_to(f)) {
                return Err(refuse(cli::CODE_INVALID_OPERATION, "rules", MSG_COND_FORMULA).into());
            }
        }
        Ok(())
    }

    /// unkeptPriorities refuses a priority the plan gives two of o's rules
    /// unless each keeps the priority its replaced rule had (own): a block
    /// whose rules already share a priority is taken back as read shows it.
    /// invalid_operation at rules, as the rule checked without the document.
    pub(crate) fn unkept_priorities(&self, own: &[bool]) -> gostd::Result<()> {
        for (i, r) in self.rules.iter().enumerate() {
            let twice =
                |(j, q): (usize, &CondRule)| q.priority == r.priority && !(own[i] && own[j]);
            if r.priority.is_some() && self.rules[..i].iter().enumerate().any(twice) {
                return Err(refuse(cli::CODE_INVALID_OPERATION, "rules", MSG_COND_PRIORITY).into());
            }
        }
        Ok(())
    }
}

impl CondRule {
    /// keeps reports whether r writes old, a rule of a block whose areas'
    /// top-left cell is (row, col), as it is: it shows the same
    /// (sheet.ShowRule, sheet.SameRuleView), with the same priority when r
    /// gives one and the same dxf as read shows it.
    pub(crate) fn keeps(&self, old: &CFRule, row: i64, col: i64, dx: &mut DxfLookup) -> bool {
        let Some((v, _)) = xlsx_sheet::show_rule(old, row, col) else {
            return false;
        };
        if !xlsx_sheet::same_rule_view(&self.view(), &v)
            || self.priority.is_some_and(|p| p != v.priority)
        {
            return false;
        }
        let shown = if v.has_dxf {
            dx.shown(v.dxf_id)
        } else {
            Default::default()
        };
        self.dxf
            .as_ref()
            .map(CondDxf::format)
            .unwrap_or_default()
            .key()
            == shown.key()
    }

    /// view is r as sheet.RuleView shows a rule (its priority and dxf
    /// aside).
    pub(crate) fn view(&self) -> xlsx_sheet::RuleView {
        xlsx_sheet::RuleView {
            type_: self.type_.to_string(),
            operator: self.operator.as_deref().unwrap_or_default().into(),
            formulas: self.formulas.clone(),
            text: self.text.clone().unwrap_or_default(),
            rank: self.rank,
            std_dev: self.std_dev,
            percent: deref_bool(self.percent),
            bottom: deref_bool(self.bottom),
            above_average: self.above_average.filter(|above| !above),
            equal_average: deref_bool(self.equal_average),
            stop_if_true: deref_bool(self.stop_if_true),
            ..Default::default()
        }
    }

    /// stored converts r, rule i of the plan, to its stored form at
    /// priority: the type and operator as OOXML spells them, formulas
    /// through storeValidationFormula (was the replaced rule's stored
    /// texts), a text or blank rule's formula from sheet.RuleFormula at
    /// (row, col), the dxf through edit.Styles.WithDxf. old_dxf, when there
    /// is one, is the replaced rule's dxf, which shows as r's: the rule keeps
    /// it (as a kept rule keeps its bytes), so that changing a rule's
    /// other settings leaves the styles part alone.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stored(
        &self,
        i: usize,
        priority: i64,
        was: &[String],
        old_dxf: Option<i64>,
        row: i64,
        col: i64,
        env: &Env,
    ) -> gostd::Result<CFRule> {
        let field = format!("rules[{i}]");
        let mut out = CFRule {
            priority,
            has_priority: true,
            above_average: self.above_average.unwrap_or(true),
            stop_if_true: deref_bool(self.stop_if_true),
            percent: deref_bool(self.percent),
            bottom: deref_bool(self.bottom),
            equal_average: deref_bool(self.equal_average),
            type_: self.type_.stored().into(),
            operator: self
                .operator
                .as_ref()
                .map(|op| op.stored().into())
                .unwrap_or_default(),
            rank: self.rank.unwrap_or_default(),
            has_rank: self.rank.is_some(),
            std_dev: self.std_dev.unwrap_or_default(),
            has_std_dev: self.std_dev.is_some(),
            ..Default::default()
        };
        for (k, f) in self.formulas.iter().enumerate() {
            let was = was.get(k).map_or("", String::as_str);
            out.formulas.push(store_validation_formula(
                Some(f),
                was,
                &format!("{field}.formulas[{k}]"),
            )?);
        }
        let text = self.text.as_deref().unwrap_or_default();
        if let Some(f) = xlsx_sheet::rule_formula(&out.type_, text, row, col) {
            if let Err(err) = xlsx_formula::validate(&f) {
                let msg = format!("the text does not make a formula Excel can store: {err}");
                return Err(
                    refuse(cli::CODE_INVALID_OPERATION, &format!("{field}.text"), msg).into(),
                );
            }
            out.text = text.into();
            out.operator = xlsx_sheet::TEXT_RULE_OPERATOR
                .get(out.type_.as_str())
                .copied()
                .unwrap_or_default()
                .into();
            out.formulas = vec![f];
        }
        (out.dxf_id, out.has_dxf) = match (old_dxf, &self.dxf) {
            (Some(id), _) => (id, true),
            (None, Some(d)) => (d.stored(&format!("{field}.dxf"), env)?, true),
            (None, None) => (0, false),
        };
        Ok(out)
    }
}

impl CondDxf {
    /// format is d in range.format's fields as cellfmt shows them.
    pub(crate) fn format(&self) -> xlsx_cellfmt::Format {
        xlsx_cellfmt::Format {
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            color: rgb(&self.color),
            fill: rgb(&self.fill),
            border: self.border.as_ref().map(|b| b.stored().into()),
            border_color: rgb(&self.border_color),
            ..Default::default()
        }
    }

    /// stored is the id of the dxfs entry d is written as
    /// (edit.Styles.WithDxf); field is d's place in the plan.
    fn stored(&self, field: &str, env: &Env) -> gostd::Result<i64> {
        let unreadable = |msg: String, detail: String| {
            Err(Rejection {
                detail,
                ..refuse(cli::CODE_UNREADABLE_TARGET, field, msg)
            }
            .into())
        };
        let st = match env.ws.styles() {
            Err(err) if err.is(&xlsx_edit::err_no_styles()) => {
                return unreadable("the workbook has no styles part".into(), err.to_string());
            }
            st => st.map_err(|err| from_edit(err, field))?,
        };
        let f = self.format();
        let f = xlsx_edit::CellFormat {
            bold: f.bold,
            italic: f.italic,
            underline: f.underline,
            color: f.color,
            fill: f.fill,
            border: f.border,
            border_color: f.border_color,
            ..Default::default()
        };
        st.with_dxf(&f).or_else(|err| {
            if err.is(&xlsx_edit::err_dxfs_other()) {
                return unreadable(err.to_string(), String::new());
            }
            if err.find::<xlsx_edit::DxfTaken>().is_some() {
                return unreadable(
                    "the workbook already names the dxfs entry this format would be added as"
                        .into(),
                    err.to_string(),
                );
            }
            if err.is(&opc::err_limit()) {
                return Err(err);
            }
            Err(refuse(cli::CODE_INVALID_OPERATION, field, err.to_string()).into())
        })
    }
}

/// replacedWritable refuses replacing a rule the tool cannot write back:
/// every rule of the blocks inside at that the new block does not keep
/// (kept, for the block old at at's areas) must show in full
/// (sheet.ShowRule without a read-only reason).
pub(crate) fn replaced_writable(
    blocks: &[CFBlock],
    inside: &[i64],
    old: Option<i64>,
    kept: &[bool],
    sheet_name: &str,
) -> gostd::Result<()> {
    for &bi in inside {
        let b = &blocks[bi as usize];
        let (row, col) = xlsx_sheet::top_left(&b.areas);
        for (j, r) in b.rules.iter().enumerate() {
            if old == Some(bi) && kept.get(j) == Some(&true) {
                continue;
            }
            if !xlsx_sheet::show_rule(r, row, col)
                .is_some_and(|(_, read_only)| read_only.is_empty())
            {
                let msg = "a rule inside the range is read-only (a color scale, data bar or icon set, or one holding what the tool does not model); the tool does not replace it, but range.delete_conditional_format removes it";
                return Err(Rejection {
                    detail: sqref_text(sheet_name, &b.areas),
                    ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
                }
                .into());
            }
        }
    }
    Ok(())
}

/// dxfLookup shows dxfs entries for comparison, opening the styles part
/// on first use; an entry it cannot find (or a workbook without a
/// readable styles part) shows as nothing.
pub(crate) struct DxfLookup {
    env: Rc<Env>,
    /// st is the styles part once asked for, None in it when it cannot be
    /// opened.
    st: Option<Option<Rc<xlsx_edit::Styles>>>,
}

impl DxfLookup {
    /// new is a lookup in env's working copy that has opened nothing.
    pub(crate) fn new(env: &Rc<Env>) -> DxfLookup {
        DxfLookup {
            env: env.clone(),
            st: None,
        }
    }

    /// shown returns dxfs entry id as cellfmt.OfDxf shows it.
    pub(crate) fn shown(&mut self, id: i64) -> xlsx_cellfmt::Format {
        let st = self.st.get_or_insert_with(|| self.env.ws.styles().ok());
        st.as_ref()
            .and_then(|st| st.dxf(id))
            .map(|x| xlsx_cellfmt::of_dxf(&x).0)
            .unwrap_or_default()
    }
}

/// sheetCondFormats returns s's conditionalFormatting elements as they
/// stand ("" for none) and their blocks. Bytes sheet.ReadConditionalFormats
/// cannot read make the op's target unreadable.
pub(crate) fn sheet_cond_formats(s: &xlsx_edit::Sheet) -> gostd::Result<(String, Vec<CFBlock>)> {
    let xml = s
        .element("conditionalFormatting")
        .map_err(|err| from_edit(err, "at"))?
        .unwrap_or_default();
    if xml.is_empty() {
        return Ok(Default::default());
    }
    let blocks = xlsx_sheet::read_conditional_formats(&xml).map_err(|err| {
        let msg = format!(
            "{} conditional formats cannot be edited safely",
            xlsx_model::sheet_id(&s.name())
        );
        Rejection {
            detail: err.to_string(),
            ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
        }
    })?;
    Ok((xml, blocks))
}

/// x14Priorities returns the priorities of s's extension-list (x14)
/// rules (sheet.X14RulePriorities); an extension list that cannot be
/// lexed makes the target unreadable.
pub(crate) fn x14_priorities(s: &xlsx_edit::Sheet) -> gostd::Result<Vec<i64>> {
    let ext = s
        .element("extLst")
        .map_err(|err| from_edit(err, "at"))?
        .unwrap_or_default();
    if ext.is_empty() {
        return Ok(Vec::new());
    }
    xlsx_sheet::x14_rule_priorities(&ext).map_err(|err| {
        let msg = format!(
            "{} extension list cannot be read",
            xlsx_model::sheet_id(&s.name())
        );
        Rejection {
            detail: err.to_string(),
            ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
        }
        .into()
    })
}
