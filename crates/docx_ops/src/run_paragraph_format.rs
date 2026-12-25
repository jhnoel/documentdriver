use crate::*;
use ooxml_tree::Node;
use std::collections::HashSet;
use std::rc::Rc;

/// FormatParagraph is paragraph.format (docxdriver's format_paragraph).
#[derive(Clone, Default, godrive::Plan)]
pub struct FormatParagraph {
    #[tag(
        json = "at",
        doc = "One address or a nonempty list. In a list, $name of a list html stands for all its paragraphs."
    )]
    pub at: ParagraphTargets,
    #[tag(
        json = "style",
        default_ = "null",
        doc = "The id of a paragraph style of the document, or of one of Word (Heading1 to Heading9, Title, Subtitle, Quote, IntenseQuote, ListParagraph), which is added when the document lacks it."
    )]
    pub style: Option<String>,
    #[tag(
        json = "alignment",
        default_ = "null",
        enum_ = "left,center,right,justify=both",
        schema = "w:ST_Jc",
        doc = "Where the lines stand."
    )]
    pub alignment: Option<String>,
    #[tag(
        json = "indent_left",
        default_ = "null",
        doc = "From the left margin, -1584 to 1584."
    )]
    pub indent_left: Option<SignedPoints>,
    #[tag(
        json = "indent_right",
        default_ = "null",
        doc = "From the right margin, -1584 to 1584."
    )]
    pub indent_right: Option<SignedPoints>,
    #[tag(
        json = "first_line_indent",
        doc = "The first line's, from indent_left; negative is hanging, 0 is none. -1584 to 1584."
    )]
    pub first_line_indent: Option<SignedPoints>,
    #[tag(json = "space_before", default_ = "null", doc = "0 to 1584.")]
    pub space_before: Option<Points>,
    #[tag(json = "space_after", default_ = "null", doc = "0 to 1584.")]
    pub space_after: Option<Points>,
    #[tag(
        json = "line_spacing",
        default_ = "null",
        doc = "{\"mode\": \"multiple\", \"value\": 1.5} is one and a half lines; {\"mode\": \"exact\", \"value\": 14} is 14 points."
    )]
    pub line_spacing: Option<LineSpacing>,
    #[tag(
        json = "page_break_before",
        default_ = "null",
        doc = "Whether the paragraph starts a new page; false also where its style says so."
    )]
    pub page_break_before: Option<bool>,
    #[tag(
        json = "clear",
        default_ = "[]",
        doc = "Properties to remove from the paragraph, so that it has its style's.",
        enum_ = "style,alignment,indent_left,indent_right,first_line_indent,space_before,space_after,line_spacing,page_break_before"
    )]
    pub clear: Vec<String>,
}

impl Spec for FormatParagraph {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opParagraphFormat is paragraph.format's entry in the operation table.
pub(crate) fn op_paragraph_format() -> OpDef {
    OpDef {
        name: "paragraph.format".into(),
        new: Some(Rc::new(|| Box::new(FormatParagraph::default()))),
        rules: format_paragraph_rules(),
        ..Default::default()
    }
}

impl Env {
    /// paragraph resolves a paragraph address of the main document: an id as
    /// read shows it ("0A1B2C3D", "0A1B2C3D~2") or an alias. A paragraph an
    /// earlier operation joined away is not_found, naming its survivor; so is
    /// one read does not show (hiddenParagraph).
    pub(crate) fn paragraph(
        &self,
        at: &ParagraphAddress,
    ) -> std::result::Result<(Node, String), gostd::Error> {
        let mut id = at.0.clone();
        let reg = self.work().registry();
        if at.is_alias() {
            let name = id.strip_prefix('$').unwrap_or(&id);
            id = reg
                .alias(name)
                .map_err(|err| reject("not_found", "at", err.to_string()))?;
        }
        let id = gostd::strings::to_upper(&id);
        if let Some(p) = reg.paragraph(&id) {
            hidden_paragraph(p, &id)?;
            return Ok((p, id));
        }
        if let Some(s) = reg.joined(&id) {
            return Err(reject(
                "not_found",
                "at",
                format!("paragraph {id} was joined into {s} by an earlier operation"),
            ));
        }
        Err(reject(
            "not_found",
            "at",
            format!("paragraph not found: {id}"),
        ))
    }
}

/// pprState is the modelled paragraph-property state (typed.rs PPrState).
/// left and right are the margins in twips, read from the name the
/// part's conformance class writes them under (w:left and w:right in a
/// Transitional part, w:start and w:end in a Strict one: model.Side) or,
/// without it, the other (marginState); leftForms and rightForms are the
/// margin's other attributes as they stand (w:start beside w:left, the
/// character units), "" for none, so a margin written in another form is
/// a change even where its twips are the same. jc is the alignment as
/// the part spells it (start for left in a Strict part).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PprState {
    pub(crate) style: Option<String>,
    pub(crate) jc: Option<String>,
    pub(crate) first_line_chars: Option<i64>,
    pub(crate) hanging_chars: Option<i64>,
    pub(crate) first_line: Option<i64>,
    pub(crate) hanging: Option<i64>,
    pub(crate) left: Option<i64>,
    pub(crate) right: Option<i64>,
    pub(crate) left_forms: String,
    pub(crate) right_forms: String,
    pub(crate) space_before: Option<i64>,
    pub(crate) space_after: Option<i64>,
    pub(crate) line: Option<i64>,
    pub(crate) line_rule: Option<String>,
    /// page_break_before is w:pageBreakBefore, absent when not stored.
    pub(crate) page_break_before: Option<bool>,
}

/// attrInt returns node n's attribute local as an integer pointer, or nil.
pub(crate) fn attr_int(n: impl Into<Option<Node>>, local: &str) -> Option<i64> {
    let v = docx_model::attr(n.into()?, local)?;
    gostd::strconv::parse_int(&v, 10, 64).ok()
}

/// attrStr returns node n's attribute local as a string pointer, or nil.
pub(crate) fn attr_str(n: impl Into<Option<Node>>, local: &str) -> Option<String> {
    docx_model::attr(n.into()?, local).map(|v| v.into_owned())
}

/// readPPr returns the formatting state of paragraph p's properties.
pub(crate) fn read_p_pr(p: impl Into<Option<Node>>) -> PprState {
    let Some(p) = p.into() else {
        return PprState::default();
    };
    let Some(ppr) = docx_model::child_w(p, "pPr") else {
        return PprState::default();
    };
    let ind = docx_model::child_w(ppr, "ind");
    let (left, left_forms) = margin_state(ind, docx_model::side(p, "left"));
    let (right, right_forms) = margin_state(ind, docx_model::side(p, "right"));
    let sp = docx_model::child_w(ppr, "spacing");
    PprState {
        style: attr_str(docx_model::child_w(ppr, "pStyle"), "val"),
        jc: attr_str(docx_model::child_w(ppr, "jc"), "val"),
        first_line_chars: attr_int(ind, "firstLineChars"),
        hanging_chars: attr_int(ind, "hangingChars"),
        first_line: attr_twips(ind, "firstLine"),
        hanging: attr_twips(ind, "hanging"),
        left,
        right,
        left_forms,
        right_forms,
        space_before: attr_twips(sp, "before"),
        space_after: attr_twips(sp, "after"),
        line: attr_twips(sp, "line"),
        line_rule: attr_str(sp, "lineRule"),
        page_break_before: docx_model::child_w(ppr, "pageBreakBefore").map(page_break),
    }
}

/// marginState returns the margin local w:ind element ind (nil for none)
/// states in twips (attrTwips: a universal measure read to the twip),
/// from local (left or right, or in a Strict part start or end) or,
/// without it, the margin's other name, and its other attributes
/// (otherIndentForms) as they stand, "" for none.
pub(crate) fn margin_state(ind: impl Into<Option<Node>>, local: &str) -> (Option<i64>, String) {
    let Some(ind) = ind.into() else {
        return (None, String::new());
    };
    let mut v = attr_twips(ind, local);
    let mut forms = String::new();
    for &other in OTHER_INDENT_FORMS.get(local).copied().unwrap_or_default() {
        if let Some(a) = docx_model::attr(ind, other) {
            forms.push_str(&format!("{other}={a} "));
            if v.is_none() && matches!(other, "start" | "end" | "left" | "right") {
                v = attr_twips(ind, other);
            }
        }
    }
    (v, forms)
}

/// attrTwips returns length attribute local of node n (nil for none) in
/// twips (model.TwipsMeasure: twips or a universal measure read to the
/// twip), or nil when it is absent or in neither form.
pub(crate) fn attr_twips(n: impl Into<Option<Node>>, local: &str) -> Option<i64> {
    docx_model::twips_measure(&docx_model::attr(n.into()?, local)?)
}

/// setLength sets attribute local of a w:ind or w:spacing element c to
/// v: a character unit (leftChars and the like) as the integer, a length
/// in twips through model.FormatTwips (kept as stored when it already
/// reads as v; else in the form it is held in, or with none in the
/// form of the part's conformance class); an attribute already holding
/// the value is not touched.
pub(crate) fn set_length(
    h: &ooxml_edit::Handle,
    c: impl Into<Option<Node>>,
    local: &str,
    v: i64,
) -> std::result::Result<(), gostd::Error> {
    let c = c.into();
    let cur = docx_model::attr(c, local);
    let value = if local.ends_with("Chars") {
        v.to_string()
    } else {
        docx_model::format_twips(
            cur.as_deref().unwrap_or(""),
            cur.is_some(),
            docx_model::is_strict(c),
            v,
        )
    };
    if cur.as_deref() == Some(value.as_str()) {
        return Ok(());
    }
    h.set_node_attr(c, &qname(c, local), &value)
}

/// eqS reports whether two optional strings are equally present and equal.
pub(crate) fn eq_s(a: Option<&String>, b: Option<&String>) -> bool {
    a == b
}

/// eqI reports whether two optional integers are equally present and equal.
pub(crate) fn eq_i(a: Option<&i64>, b: Option<&i64>) -> bool {
    a == b
}

impl PprState {
    /// equal reports whether two formatting states agree on all fields.
    pub(crate) fn equal(&self, t: &PprState) -> bool {
        self == t
    }
}

impl FormatParagraph {
    /// target is para_format_target: the state after the request, in the
    /// names of the conformance class strict says the paragraph's part is
    /// in (an alignment of left is start in a Strict part: model.SideIn).
    /// An alignment the paragraph already has under its other name (start
    /// for left, as read shows it: model.SideOf) is kept.
    pub(crate) fn target(&self, cur: &PprState, strict: bool) -> PprState {
        let mut t = cur.clone();
        if let Some(style) = &self.style {
            t.style = Some(style.clone());
        }
        if let Some(a) = &self.alignment {
            let a = if a == "justify" { "both" } else { a };
            if cur
                .jc
                .as_ref()
                .is_none_or(|jc| docx_model::side_of(jc) != docx_model::side_of(a))
            {
                t.jc = Some(docx_model::side_in(strict, a).to_string());
            }
        }
        if let Some(v) = self.indent_left {
            (t.left, t.left_forms) = (Some(v.0), String::new());
        }
        if let Some(v) = self.indent_right {
            (t.right, t.right_forms) = (Some(v.0), String::new());
        }
        if let Some(SignedPoints(v)) = self.first_line_indent {
            (t.first_line_chars, t.hanging_chars, t.first_line, t.hanging) =
                (None, None, None, None);
            if v >= 0 {
                t.first_line = Some(v);
            } else {
                t.hanging = Some(v.wrapping_neg());
            }
        }
        if let Some(v) = self.space_before {
            t.space_before = Some(v.0);
        }
        if let Some(v) = self.space_after {
            t.space_after = Some(v.0);
        }
        if let Some(l) = &self.line_spacing {
            match l.mode.as_str() {
                "multiple" => {
                    // Without a w:lineRule the line is a multiple already.
                    t.line = Some(line_units(l.multiple) as i64);
                    if cur.line.is_none() || cur.line_rule.is_some() {
                        t.line_rule = Some("auto".into());
                    }
                }
                "exact" => (t.line, t.line_rule) = (Some(l.points.0), Some("exact".into())),
                "at_least" => (t.line, t.line_rule) = (Some(l.points.0), Some("atLeast".into())),
                _ => {}
            }
        }
        if self.page_break_before.is_some() {
            t.page_break_before = self.page_break_before;
        }
        for c in &self.clear {
            match c.as_str() {
                "page_break_before" => t.page_break_before = None,
                "style" => t.style = None,
                "alignment" => t.jc = None,
                "indent_left" => (t.left, t.left_forms) = (None, String::new()),
                "indent_right" => (t.right, t.right_forms) = (None, String::new()),
                "first_line_indent" => {
                    (t.first_line, t.hanging, t.first_line_chars, t.hanging_chars) =
                        (None, None, None, None)
                }
                "space_before" => t.space_before = None,
                "space_after" => t.space_after = None,
                "line_spacing" => (t.line, t.line_rule) = (None, None),
                _ => {}
            }
        }
        t
    }

    /// checkStored refuses an indent or a line spacing outside Word's range
    /// unless it is the one the paragraph holds, cur (Rule.Stored): read shows
    /// a stored one whatever its size, so sent back it is kept.
    pub(crate) fn check_stored(&self, cur: &PprState) -> std::result::Result<(), gostd::Error> {
        let first_line = cur.hanging.map(i64::wrapping_neg).or(cur.first_line);
        for (v, cur, field) in [
            (self.indent_left, cur.left, "indent_left"),
            (self.indent_right, cur.right, "indent_right"),
            (self.first_line_indent, first_line, "first_line_indent"),
        ] {
            if let Some(v) = v {
                beyond_stored(v.0, -MAX_LENGTH, MAX_LENGTH, cur, field, INDENT_MSG)?;
            }
        }
        let Some(l) = &self.line_spacing else {
            return Ok(());
        };
        let rule = cur.line_rule.as_deref().unwrap_or("auto");
        const FIELD: &str = "line_spacing.value";
        if l.mode == "multiple" {
            let kept = rule == "auto"
                && cur
                    .line
                    .is_some_and(|line| line_units(l.multiple) == line as f64);
            if bad_multiple(l.multiple) && !kept {
                return Err(reject("invalid_operation", FIELD, LINE_MULTIPLE_MSG));
            }
            return Ok(());
        }
        let stored_rule = match l.mode.as_str() {
            "exact" => "exact",
            "at_least" => "atLeast",
            _ => "",
        };
        let line = cur.line.filter(|_| rule == stored_rule);
        beyond_stored(l.points.0, 0, MAX_LENGTH, line, FIELD, LINE_SPACING_MSG)
    }

    /// cancelChars records in t, the state after the request, the zero
    /// character unit each indent the request sets needs where the paragraph
    /// inherits a nonzero one (chars, from view.InheritedIndentChars, in
    /// Transitional names): the written indent's own forms are then that
    /// zero alone (Word's way to let twips override a style's character
    /// indent), named as the conformance class strict says the part is in
    /// spells it, so a paragraph already holding it is unchanged.
    pub(crate) fn cancel_chars(&self, t: &mut PprState, chars: &[String], strict: bool) {
        let has = |name: &str| chars.iter().any(|c| c == name);
        let zero = |name: &str| has(name).then_some(0);
        if self.indent_left.is_some() && has("leftChars") {
            t.left_forms = docx_model::side_in(strict, "leftChars").to_string() + "=0 ";
        }
        if self.indent_right.is_some() && has("rightChars") {
            t.right_forms = docx_model::side_in(strict, "rightChars").to_string() + "=0 ";
        }
        if self.first_line_indent.is_some() {
            (t.first_line_chars, t.hanging_chars) = (zero("firstLineChars"), zero("hangingChars"));
        }
    }
}

impl FormatParagraph {
    /// Run formats the addressed paragraphs (typed.rs format_paragraph_typed): its style,
    /// alignment, indentation and spacing, recorded as a w:pPrChange with the
    /// paragraph's base properties before the change; direct mode accepts it.
    /// A paragraph whose pending w:pPrChange cannot take the change
    /// (guard_format_change) is refused, as is a style the document does not
    /// declare.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.main()?;
        if let Some(style) = &self.style {
            let (_, fault) = env.read_styles();
            if !fault.is_empty() {
                return Err(style_unreadable("style", style, &fault));
            }
            if !env.provide_style("style", style, "paragraph")? {
                return Err(env.undeclared("style", style, ""));
            }
        }
        let mut seen = HashSet::with_capacity(self.at.items.len());
        for (i, at) in self.at.items.iter().enumerate() {
            if !seen.insert(at) {
                continue;
            }
            self.format_one(env, at).map_err(|err| {
                amend_rejection(err, |r| {
                    if r.field == "at" {
                        r.field = self.at.field(i);
                    }
                })
            })?;
        }
        Ok(())
    }

    /// formatOne applies the same direct or tracked change used by scalar plans.
    pub(crate) fn format_one(
        &self,
        env: &Env,
        at: &ParagraphAddress,
    ) -> std::result::Result<(), gostd::Error> {
        let (part, p, id) = env.story_paragraph(
            at,
            Stories(STORY_CHROME.0 | STORY_NOTE.0),
            "paragraph.format",
        )?;
        env.guard_format_change(p, &id, "at")?;
        let cur = read_p_pr(p);
        let mut want = self.target(&cur, docx_model::is_strict(p));
        self.check_stored(&cur)?;
        let mut chars = Vec::new();
        if self.indent_left.is_some()
            || self.indent_right.is_some()
            || self.first_line_indent.is_some()
        {
            chars = docx_view::load_styles(&env.read_model())
                .inherited_indent_chars(want.style.as_deref().unwrap_or(""), want.style.is_some());
            self.cancel_chars(&mut want, &chars, docx_model::is_strict(p));
        }
        if want.equal(&cur) {
            return Ok(());
        }
        let h = env
            .work()
            .core()
            .range(&part, &format!("paragraph {id}"), p, p)?;
        let ppr = h.ensure_in(p, &docx_edit::w("pPr"))?;
        env.reviser()
            .property(&h, ppr, &mut || apply_p_pr(&h, ppr, &cur, &want, &chars))?;
        env.sync_adoption(&part, p)
    }
}

impl Env {
    /// Refuses, at field, a paragraph with a pending w:pPrChange a change of
    /// its properties cannot fold into. The plan author's own takes it in
    /// track mode: the record keeps the properties before the first change,
    /// so one suggestion holds them all, as Word does. Another author's would
    /// put the change under their name, and direct mode would settle it.
    pub(crate) fn guard_format_change(
        &self,
        p: Node,
        id: &str,
        field: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let Some(change) =
            docx_model::child_w(p, "pPr").and_then(|ppr| docx_model::child_w(ppr, "pPrChange"))
        else {
            return Ok(());
        };
        let has = if self.mode.0 == MODE_DIRECT {
            "a pending format change"
        } else if docx_model::attr_or(change, "author") != self.author {
            "another author's pending format change"
        } else {
            return Ok(());
        };
        Err(reject_pending(
            field,
            format!("paragraph {id} has {has} (w:pPrChange); accept or reject it first"),
        ))
    }
}

/// applyPPr rewrites the modelled children of ppr from cur to want
/// (typed.rs apply_para_format); new children go where the schema puts
/// them. An indent written takes the other forms of the same indent
/// with it and cancels a character unit the paragraph inherits
/// (writtenIndentForm, chars from view.InheritedIndentChars); a left or
/// right indent cleared takes its strict and character-unit forms with
/// it (otherIndentForms). Each margin is written only when it changes,
/// so the other keeps its form, under the name the part's conformance
/// class gives it (model.Side: w:start and w:end in a Strict part).
pub(crate) fn apply_p_pr(
    h: &ooxml_edit::Handle,
    ppr: Node,
    cur: &PprState,
    want: &PprState,
    chars: &[String],
) -> std::result::Result<(), gostd::Error> {
    /// Value is what an attribute is set to; None removes it.
    enum Value<'a> {
        Length(i64),
        Text(&'a str),
        None,
    }
    let length = |v: Option<i64>| v.map_or(Value::None, Value::Length);
    let val = |local: &str, v: Option<&String>| {
        let Some(v) = v else {
            return match docx_model::child_w(ppr, local) {
                Some(c) => h.remove_node(c),
                None => Ok(()),
            };
        };
        let c = h.ensure_in(ppr, &docx_edit::w(local.to_string()))?;
        h.set_node_attr(c, &qname(ppr, "val"), v)
    };
    let set = |local: &str, attrs: &[(&str, Value)]| {
        let c = h.ensure_in(ppr, &docx_edit::w(local.to_string()))?;
        for (name, v) in attrs {
            match v {
                Value::Length(v) => set_length(h, c, name, *v)?,
                Value::Text(s) => h.set_node_attr(c, &qname(ppr, name), s)?,
                Value::None => {
                    let mut last = Ok(());
                    for x in c.attrs() {
                        if x.name == *name
                            || x.name.strip_suffix(name).is_some_and(|p| p.ends_with(':'))
                        {
                            last = h.remove_node_attr(c, x.name);
                        }
                    }
                    last?;
                }
            }
            if local == "ind" {
                if let Value::Length(_) = v {
                    written_indent_form(h, c, name, chars)?;
                } else if matches!(*name, "left" | "right" | "start" | "end") {
                    remove_other_indent_forms(h, c, name)?;
                }
            }
        }
        if c.attrs().is_empty() {
            return h.remove_node(c);
        }
        Ok(())
    };
    if !eq_s(cur.style.as_ref(), want.style.as_ref()) {
        val("pStyle", want.style.as_ref())?;
    }
    if !eq_s(cur.jc.as_ref(), want.jc.as_ref()) {
        val("jc", want.jc.as_ref())?;
    }
    if !eq_i(cur.first_line.as_ref(), want.first_line.as_ref())
        || !eq_i(cur.hanging.as_ref(), want.hanging.as_ref())
        || !eq_i(
            cur.first_line_chars.as_ref(),
            want.first_line_chars.as_ref(),
        )
        || !eq_i(cur.hanging_chars.as_ref(), want.hanging_chars.as_ref())
    {
        set(
            "ind",
            &[
                ("firstLineChars", length(want.first_line_chars)),
                ("hangingChars", length(want.hanging_chars)),
                ("firstLine", length(want.first_line)),
                ("hanging", length(want.hanging)),
            ],
        )?;
    }
    if !eq_i(cur.left.as_ref(), want.left.as_ref()) || cur.left_forms != want.left_forms {
        set("ind", &[(docx_model::side(ppr, "left"), length(want.left))])?;
    }
    if !eq_i(cur.right.as_ref(), want.right.as_ref()) || cur.right_forms != want.right_forms {
        set(
            "ind",
            &[(docx_model::side(ppr, "right"), length(want.right))],
        )?;
    }
    if !eq_i(cur.space_before.as_ref(), want.space_before.as_ref())
        || !eq_i(cur.space_after.as_ref(), want.space_after.as_ref())
        || !eq_i(cur.line.as_ref(), want.line.as_ref())
        || !eq_s(cur.line_rule.as_ref(), want.line_rule.as_ref())
    {
        set(
            "spacing",
            &[
                ("before", length(want.space_before)),
                ("after", length(want.space_after)),
                ("line", length(want.line)),
                (
                    "lineRule",
                    want.line_rule.as_deref().map_or(Value::None, Value::Text),
                ),
            ],
        )?;
    }
    if cur.page_break_before != want.page_break_before {
        set_page_break(h, ppr, want.page_break_before)?;
    }
    Ok(())
}

/// page_break reports whether w:pageBreakBefore element n is on.
pub(crate) fn page_break(n: Node) -> bool {
    !matches!(&*docx_model::attr_or(n, "val"), "0" | "false" | "off")
}

/// set_page_break gives paragraph properties ppr the page break on, or none
/// of their own; one that says the same stays as it is stored.
pub(crate) fn set_page_break(
    h: &ooxml_edit::Handle,
    ppr: Node,
    on: Option<bool>,
) -> std::result::Result<(), gostd::Error> {
    let stored = docx_model::child_w(ppr, "pageBreakBefore");
    match (on, stored) {
        (None, None) => {}
        (Some(on), Some(c)) if page_break(c) == on => {}
        (None, Some(c)) => h.remove_node(c)?,
        (Some(true), Some(c)) => remove_w(h, c, "val")?,
        (Some(true), None) => {
            h.ensure_in(ppr, &docx_edit::w("pageBreakBefore"))?;
        }
        (Some(false), _) => {
            let c = h.ensure_in(ppr, &docx_edit::w("pageBreakBefore"))?;
            h.set_node_attr(c, &qname(ppr, "val"), "0")?;
        }
    }
    Ok(())
}

/// qname is the qualified name of WordprocessingML attribute local at n:
/// in the prefix bound to n's own WordprocessingML namespace (Strict in
/// a Strict part), else to the Transitional one, else w.
pub(crate) fn qname(n: impl Into<Option<Node>>, local: &str) -> String {
    if let Some(n) = n.into() {
        if docx_edit::wml().has(n)
            && let Some(p) = n.lookup_namespace(n.space()).filter(|p| !p.is_empty())
        {
            return format!("{p}:{local}");
        }
        if let Some(p) = n
            .lookup_namespace(docx_model::NSW)
            .filter(|p| !p.is_empty())
        {
            return format!("{p}:{local}");
        }
    }
    format!("w:{local}")
}
