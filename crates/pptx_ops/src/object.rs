use crate::*;
use gostd::fmt::q;
use gostd::{Result, bail, errorf};
use pptx_ops_edit as edit;
use pptx_ops_edit::{Handle, Line, Ref};
use pptx_ops_prop as prop;
use pptx_ops_prop::Units;
use pptx_ops_text as text;
use std::any::Any;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

gostd::sentinel! {
    /// ErrNotImplemented is returned for plan operations and fields that
    /// arrive in a later milestone.
    pub fn err_not_implemented = "not implemented yet"
}

gostd::sentinel! {
    /// ErrMissing is returned when an operation lacks a field it needs: a
    /// choice the tool does not make for the agent.
    pub fn err_missing = "missing field"
}

impl Plan {
    /// Compile checks every operation's values as far as it can without the
    /// deck and turns the plan into operations. Every fault is reported, each
    /// as an invalid_operation with the path of the field it is about; the
    /// error is a cli.Errors.
    pub fn compile(&mut self) -> Result<Vec<Box<dyn Op>>> {
        let units = Units(self.units.clone());
        let mut out = Vec::new();
        let mut c = Compiler::default();
        for (i, spec) in self.ops.iter().enumerate() {
            c.path = cli::index("ops", i as i64);
            c.fields = spec.plan_fields();
            let n = c.errs.len();
            let op = c.compile(&**spec, &units);
            if c.errs.len() == n {
                out.extend(op);
            }
        }
        if !c.errs.is_empty() {
            return Err(c.errs.into());
        }
        self.slides = c.slides;
        Ok(out)
    }

    /// Slides lists the slides the compiled plan's operations address, in
    /// the order first used.
    pub fn slides(&self) -> Vec<String> {
        self.slides.clone()
    }
}

/// compiler holds what Compile tracks across operations: the slide each
/// alias was defined on (an object alias's slide; a slide alias's is
/// $name itself, which the transaction resolves when it runs), which
/// aliases name slides, the slides used, and the errors.
#[derive(Clone, Default)]
pub(crate) struct Compiler {
    pub(crate) aliases: HashMap<String, String>,
    /// slideAlias holds the aliases slide.add and slide.duplicate
    /// defined.
    pub(crate) slide_alias: HashSet<String>,
    pub(crate) slides: Vec<String>,
    pub(crate) errs: cli::Errors,
    pub(crate) path: String,
    pub(crate) fields: Vec<cli::Field>,
}

impl Compiler {
    /// fail records an invalid_operation at field ("" for the operation).
    pub(crate) fn fail(&mut self, field: &str, msg: impl Into<String>) {
        let path = if field.is_empty() {
            self.path.clone()
        } else {
            cli::join(&self.path, field)
        };
        self.errs
            .push(cli::Error::new(cli::CODE_INVALID_OPERATION, &path, msg));
    }

    /// check records err, naming the field its message starts with when that
    /// is one of the operation's fields ("box x ...", "geom: ...", a missing
    /// field).
    pub(crate) fn check(&mut self, err: Result<()>) {
        let Err(err) = err else {
            return;
        };
        let missing = err.is(&err_missing());
        let msg = err.to_string();
        let lead = msg
            .strip_prefix(&format!("{} \"", err_missing()))
            .unwrap_or(&msg);
        let known = |name: &str| self.fields.iter().any(|f| *f.name == *name);
        let mut field = lead_path(lead, &known).to_string();
        // Inside an html field the path goes on to the attribute or element
        // at fault (ops[1].html@data-foo, ops[1].html<div>).
        if field == "html" {
            if let Some(name) = html_attr(&msg) {
                field = format!("html@{name}");
            } else if let Some(name) = html_element(&msg) {
                field = format!("html<{name}>");
            }
        }
        // The path says which field it is; the message need not again.
        let cut = msg
            .strip_prefix(lead_path(lead, &known))
            .and_then(|rest| rest.strip_prefix(": "));
        self.fail(&field, cut.unwrap_or(&msg));
        if let Some(e) = self.errs.last_mut() {
            if missing {
                e.code = cli::CODE_INVALID_PLAN.into();
            }
            e.cause = Some(err);
        }
    }
}

impl Compiler {
    /// fail_html records the fault err of the html in the field at path,
    /// whose path goes on to the attribute or element at fault.
    pub(crate) fn fail_html(&mut self, path: &str, err: gostd::Error) {
        let msg = err.to_string();
        let path = if let Some(name) = html_attr(&msg) {
            format!("{path}@{name}")
        } else if let Some(name) = html_element(&msg) {
            format!("{path}<{name}>")
        } else {
            path.into()
        };
        self.fail(&path, msg);
        if let Some(e) = self.errs.last_mut() {
            e.cause = Some(err);
        }
    }
}

/// htmlAttr finds the attribute an html error is about in its message, as
/// the text grammar words it: attribute ([a-z][a-z0-9-]*).
pub(crate) fn html_attr(msg: &str) -> Option<&str> {
    msg.split("attribute ").skip(1).find_map(html_name)
}

/// htmlElement finds the element an html error is about in its message, as
/// the text grammar words it: element <([a-z][a-z0-9-]*)>.
pub(crate) fn html_element(msg: &str) -> Option<&str> {
    msg.split("element <")
        .skip(1)
        .find_map(|rest| html_name(rest).filter(|n| rest[n.len()..].starts_with('>')))
}

/// html_name returns the name [a-z][a-z0-9-]* that s starts with.
fn html_name(s: &str) -> Option<&str> {
    if !s.starts_with(|c: char| c.is_ascii_lowercase()) {
        return None;
    }
    let end = s
        .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
        .unwrap_or(s.len());
    Some(&s[..end])
}

/// missing_field is ErrMissing about the field name: why it is needed, or
/// what it holds.
pub(crate) fn missing_field(name: &str, why: &str) -> gostd::Error {
    let e = err_missing();
    errorf!(wrap e; "{e} {} ({why})", q(name))
}

impl Compiler {
    /// addr splits an address into its slide and the object id on it: a
    /// slide ("slide3": id ""), an object ("slide3/s17"), an object alias
    /// ("$name", whose slide is the one it was defined on), or a slide alias
    /// alone ("$name") or followed by an object id ("$name/s17").
    pub(crate) fn addr(
        &mut self,
        field: &str,
        at: &str,
        want_object: bool,
    ) -> Option<(String, String)> {
        if at.is_empty() {
            self.fail(
                field,
                format!("{field} is empty; give an address such as slide3/s17"),
            );
            return None;
        }
        let (slide, id);
        if let Some(tail) = at.strip_prefix('$') {
            let (name, rest) = match tail.split_once('/') {
                Some((name, rest)) => (name, Some(rest)),
                None => (tail, None),
            };
            let Some(defined) = self.aliases.get(name).cloned() else {
                self.fail(
                    field,
                    format!("alias ${name} is not defined by an earlier operation's as"),
                );
                return None;
            };
            slide = defined;
            let is_slide = self.slide_alias.contains(name);
            id = match rest {
                Some(_) if !is_slide => {
                    self.fail(field, format!("{}: ${name} names an object, and an object alias stands alone; a slide alias (slide.add or slide.duplicate with as) takes an object id, such as ${name}/s2", q(at)));
                    return None;
                }
                None if !is_slide => at.to_string(),
                None if want_object => {
                    self.fail(
                        field,
                        format!(
                            "{} names a slide; this operation needs an object, such as {at}/s17",
                            q(at)
                        ),
                    );
                    return None;
                }
                Some(rest) if !edit::valid_object_id(rest) => {
                    self.fail(field, format!("{} is not an object address; after a slide alias comes s and an object id as {} shows it, such as ${name}/s17", q(at), cli::spell("pptx", "read")));
                    return None;
                }
                rest => rest.unwrap_or_default().to_string(),
            };
        } else {
            let nested = at.contains('/');
            let (sl, obj) = at.split_once('/').unwrap_or((at, ""));
            if !sl.starts_with("slide") || sl.contains(['#', ':', '~', '$']) {
                self.fail(
                    field,
                    format!(
                        "{} is not an address; an object is slide3/s17, an alias $name",
                        q(at)
                    ),
                );
                return None;
            }
            if want_object && !nested {
                self.fail(
                    field,
                    format!(
                        "{} names a slide; this operation needs an object, such as {at}/s17",
                        q(at)
                    ),
                );
                return None;
            }
            if nested && !edit::valid_object_id(obj) {
                self.fail(field, format!("{} is not an object address; an object is s and its id as {} shows it, such as slide3/s17 (slide3/s17~2 for the second sharing id 17), or an alias $name", q(at), cli::spell("pptx", "read")));
                return None;
            }
            (slide, id) = (sl.to_string(), obj.to_string());
        }
        // A slide alias names a slide the plan made, which the result lists
        // whole, not one whose objects it compares with the input's.
        if !slide.starts_with('$') && !self.slides.contains(&slide) {
            self.slides.push(slide.clone());
        }
        Some((slide, id))
    }

    /// textAddr splits the address of a text operation: an object, or a
    /// table cell (slide3/s17/row:2/cell:1, cellSuffix).
    pub(crate) fn text_addr(&mut self, at: &str) -> (String, String, CellAt) {
        let (obj, cell) = match cell_suffix(at) {
            Ok(v) => v,
            Err(err) => {
                self.fail("at", err.to_string());
                return Default::default();
            }
        };
        let (slide, id) = self.addr("at", &obj, true).unwrap_or_default();
        (slide, id, cell)
    }

    /// slide checks a slide address of a slide operation: a slide (slide3)
    /// or a slide alias ($name, defined by an earlier slide.add or
    /// slide.duplicate), not an object or an object alias. Slide operations
    /// do not add their slides to the ones the result reads objects of.
    pub(crate) fn slide(&mut self, field: &str, at: &str) -> String {
        if at.is_empty() {
            self.fail(
                field,
                format!("{field} is empty; give a slide such as slide3"),
            );
        } else if at.contains('/') {
            self.fail(
                field,
                format!(
                    "{} names an object; {field} takes a slide such as slide3",
                    q(at)
                ),
            );
        } else if let Some(name) = at.strip_prefix('$') {
            if !self.aliases.contains_key(name) {
                self.fail(
                    field,
                    format!("alias {at} is not defined by an earlier operation's as"),
                );
            } else if !self.slide_alias.contains(name) {
                self.fail(field, format!("{at} is an alias of an object; {field} takes a slide such as slide3, or the alias of one slide.add or slide.duplicate made"));
            }
        } else if !at.starts_with("slide") {
            self.fail(
                field,
                format!("{} is not a slide address; a slide is slide3", q(at)),
            );
        }
        at.to_string()
    }

    /// beside checks the optional placement of a new slide: to (a slide)
    /// and position (before or after it), given together or not at all. what
    /// names the slide placed and otherwise where it goes without them, for
    /// the message.
    pub(crate) fn beside(
        &mut self,
        to: &Opt<String>,
        pos: &Opt<String>,
        what: &str,
        otherwise: &str,
    ) -> (String, String) {
        if to.set {
            let at = self.slide("to", &to.v);
            self.check_position(pos, &to.v);
            return (at, pos.v.clone());
        }
        if pos.set {
            self.fail("position", format!("position places {what} beside to; give to, or leave both out to place it {otherwise}"));
        }
        (String::new(), String::new())
    }

    /// check_position checks a required position, before or after to.
    fn check_position(&mut self, pos: &Opt<String>, to: &str) {
        if !pos.set {
            let why = format!("before or after {to}");
            self.check(Err(missing_field("position", &why)));
        } else if pos.v != "before" && pos.v != "after" {
            self.fail(
                "position",
                format!("position is before or after, not {}", q(&pos.v)),
            );
        }
    }

    /// define records the slide of the alias an operation creates, refusing
    /// at as a name an alias cannot have or one an earlier operation of the
    /// plan already defined.
    pub(crate) fn define(&mut self, as_: &Opt<String>, slide: &str) -> bool {
        if !as_.set {
            return false;
        }
        if edit::parse_alias(&format!("${}", as_.v)).is_none() {
            self.fail(
                "as",
                format!(
                    "alias {}: letters, digits, _ and - only, at least one",
                    q(&as_.v)
                ),
            );
            return false;
        }
        if self.aliases.contains_key(&as_.v) {
            self.fail(
                "as",
                format!(
                    "alias {} is already defined by an earlier operation",
                    q(&as_.v)
                ),
            );
            return false;
        }
        self.aliases.insert(as_.v.clone(), slide.to_string());
        true
    }

    /// defineSlide records the alias of the slide a slide.add or
    /// slide.duplicate makes, refused as define refuses one, and returns its
    /// name ("" for none or a refused one). Its slide is $name, which the
    /// transaction binds to the new slide when the operation runs.
    pub(crate) fn define_slide(&mut self, as_: &Opt<String>) -> String {
        if !self.define(as_, &format!("${}", as_.v)) {
            return String::new();
        }
        self.slide_alias.insert(as_.v.clone());
        as_.v.clone()
    }

    /// compile resolves one plan specification into a runnable operation or records its faults.
    pub(crate) fn compile(
        &mut self,
        spec: &(dyn PlanOp + 'static),
        units: &Units,
    ) -> Option<Box<dyn Op>> {
        let any: &dyn Any = spec;
        if let Some(s) = any.downcast_ref::<AddSpec>() {
            let mut s = s.clone();
            s.geom.v = stored(pptx_show::SHAPE, &s.geom.v);
            let at = self.addr("at", &s.at, false);
            if let Some((slide, _)) = &at {
                own_glue(slide, &mut s.start);
                own_glue(slide, &mut s.end);
            }
            self.check(check_add(&s));
            self.check(check_fields(
                &s.fields(),
                units,
                &s.html,
                &mut text::parse,
                None,
            ));
            let (slide, id) = at?;
            self.glue("from_glue", &s.start, &slide);
            self.glue("to_glue", &s.end, &slide);
            if !id.is_empty() {
                s.parent = some(id);
            }
            self.define(&s.alias, &slide);
            return Some(Box::new(Add {
                slide,
                units: units.clone(),
                spec: s,
            }));
        }
        if let Some(s) = any.downcast_ref::<SetSpec>() {
            let mut s = s.clone();
            s.geom.v = stored(pptx_show::SHAPE, &s.geom.v);
            let at = self.addr("at", &s.target, true);
            if let Some((slide, _)) = &at {
                own_glue(slide, &mut s.start);
                own_glue(slide, &mut s.end);
            }
            let mut kept = BTreeMap::new();
            self.check(check_fields(
                &s.fields(),
                units,
                &s.html,
                &mut text::parse_edit,
                Some(&mut kept),
            ));
            let (slide, id) = at?;
            self.glue("from_glue", &s.start, &slide);
            self.glue("to_glue", &s.end, &slide);
            s.target = id;
            return Some(Box::new(Set {
                slide,
                units: units.clone(),
                spec: s,
                kept,
            }));
        }
        if let Some(s) = any.downcast_ref::<TextSetSpec>() {
            let (slide, target, cell) = self.text_addr(&s.target);
            self.check_html(&s.html, "the new text body; \"\" for an empty one");
            return Some(Box::new(TextSet {
                slide,
                target,
                cell,
                html: s.html.v.clone(),
                delete: s.delete.v.clone(),
            }));
        }
        if let Some(s) = any.downcast_ref::<TextReplaceSpec>() {
            let whole = s.target == plan::DOCUMENT;
            let (slide, target, cell) = if whole {
                Default::default()
            } else {
                self.text_addr(&s.target)
            };
            if !s.find.set {
                self.check(Err(missing_field("select", "the text to replace")));
            } else if s.find.v.is_empty() {
                self.fail("select", "select is empty; give the text to replace");
            } else if !s.with.set {
                self.check(Err(missing_field("with", "the replacement; \"\" deletes")));
            } else if s.occ.set && s.all.set && s.all.v {
                self.fail("occurrence", "occurrence and all exclude each other");
            } else if s.occ.set && s.occ.v < 1 {
                self.fail("occurrence", "occurrence counts from 1");
            }
            if s.with.set {
                self.check(check_chars("with", &s.with.v));
            }
            let op = TextReplace {
                slide,
                target,
                cell,
                find: s.find.v.clone(),
                with: s.with.v.clone(),
                all: s.all.v,
                occurrence: s.occ.v,
            };
            return Some(if whole {
                Box::new(DocumentReplace(op))
            } else {
                Box::new(op)
            });
        }
        if let Some(s) = any.downcast_ref::<MoveSpec>() {
            let (slide, target) = self.object(&s.target);
            self.check(check_delta("dx", units, s.dx));
            self.check(check_delta("dy", units, s.dy));
            return Some(Box::new(Move {
                slide,
                target,
                units: units.clone(),
                dx: s.dx.v,
                dy: s.dy.v,
            }));
        }
        if let Some(s) = any.downcast_ref::<DeleteSpec>() {
            let (slide, target) = self.object(&s.target);
            return Some(Box::new(Delete { slide, target }));
        }
        if let Some(s) = any.downcast_ref::<DuplicateSpec>() {
            let mut s = s.clone();
            let slide;
            (slide, s.target) = self.object(&s.target);
            self.define(&s.alias, &slide);
            self.check(check_delta("dx", units, s.dx));
            self.check(check_delta("dy", units, s.dy));
            if s.name.set {
                self.check(check_chars("name", &s.name.v));
            }
            return Some(Box::new(Duplicate {
                slide,
                units: units.clone(),
                spec: s,
            }));
        }
        if let Some(s) = any.downcast_ref::<ReorderSpec>() {
            return Some(self.compile_reorder(s.clone()));
        }
        if let Some(s) = any.downcast_ref::<GroupCreateSpec>() {
            return Some(self.compile_group_create(s.clone()));
        }
        if let Some(s) = any.downcast_ref::<GroupUngroupSpec>() {
            let (slide, target) = self.object(&s.target);
            return Some(Box::new(GroupUngroup { slide, target }));
        }
        if let Some(s) = any.downcast_ref::<GroupFitSpec>() {
            let (slide, target) = self.object(&s.target);
            return Some(Box::new(GroupFit { slide, target }));
        }
        if let Some(s) = any.downcast_ref::<SlideDeleteSpec>() {
            return Some(Box::new(SlideDelete {
                slide: self.slide("at", &s.at),
            }));
        }
        if let Some(s) = any.downcast_ref::<SlideReorderSpec>() {
            let slide = self.slide("at", &s.at);
            let to = self.slide("to", &s.to);
            self.check_position(&s.pos, &s.to);
            return Some(Box::new(SlideReorder {
                slide,
                to,
                position: s.pos.v.clone(),
            }));
        }
        if let Some(s) = any.downcast_ref::<SlideSetSpeakerNotesSpec>() {
            let slide = self.slide("at", &s.at);
            self.check_html(&s.html, "the notes; \"\" for none");
            return Some(Box::new(SlideSetSpeakerNotes {
                slide,
                html: s.html.v.clone(),
            }));
        }
        if let Some(s) = any.downcast_ref::<SlideDuplicateSpec>() {
            let slide = self.slide("at", &s.at);
            let (to, position) =
                self.beside(&s.to, &s.pos, "the copy", &format!("right after {}", s.at));
            let alias = self.define_slide(&s.alias);
            return Some(Box::new(SlideDuplicate {
                slide,
                to,
                position,
                alias,
            }));
        }
        if let Some(s) = any.downcast_ref::<SlideAddSpec>() {
            if s.layout.is_empty() {
                self.fail(
                    "layout",
                    format!(
                        "layout is empty; give a layout as {} lists it, such as slideLayout2",
                        cli::spell("pptx", "read")
                    ),
                );
            }
            let (to, position) = self.beside(&s.to, &s.pos, "the slide", "at the end of the deck");
            let alias = self.define_slide(&s.alias);
            return Some(Box::new(SlideAdd {
                layout: s.layout.clone(),
                to,
                position,
                alias,
            }));
        }
        if let Some(s) = any.downcast_ref::<TableAddSpec>() {
            return Some(self.compile_table_add(s, units));
        }
        if let Some(s) = any.downcast_ref::<RowInsertSpec>() {
            return Some(self.compile_insert(&s.at, Line::Rows, s.count, &s.pos, units));
        }
        if let Some(s) = any.downcast_ref::<RowDeleteSpec>() {
            return Some(self.compile_delete(&s.at, Line::Rows, s.count, units));
        }
        if let Some(s) = any.downcast_ref::<ColumnInsertSpec>() {
            return Some(self.compile_insert(&s.at, Line::Columns, s.count, &s.pos, units));
        }
        if let Some(s) = any.downcast_ref::<ColumnDeleteSpec>() {
            return Some(self.compile_delete(&s.at, Line::Columns, s.count, units));
        }
        if let Some(s) = any.downcast_ref::<DocumentSetPropertiesSpec>() {
            let values = s.values();
            if let Some((msg, field)) = ooxml_coreprops::check(&values) {
                self.fail(&field, msg);
            }
            return Some(Box::new(DocumentSetProperties { values }));
        }
        let e = err_not_implemented();
        self.check(Err(errorf!(wrap e; "op: {}: {e}", spec.op_name())));
        None
    }

    /// object checks the at of an operation on one object and returns its
    /// slide and id, both "" when it is refused.
    fn object(&mut self, at: &str) -> (String, String) {
        self.addr("at", at, true).unwrap_or_default()
    }

    /// check_html checks a required html field, what naming it when missing.
    fn check_html(&mut self, html: &Opt<String>, what: &str) {
        if !html.set {
            self.check(Err(missing_field("html", what)));
        } else if let Err(err) = text::parse_edit(&html.v) {
            self.check(Err(errorf!(wrap err; "html: {err}")));
        }
    }

    /// compile_reorder compiles object.reorder.
    fn compile_reorder(&mut self, mut s: ReorderSpec) -> Box<dyn Op> {
        let at = self.addr("at", &s.target, true);
        let ok = at.is_some();
        let slide;
        (slide, s.target) = at.unwrap_or_default();
        if s.to == "front" || s.to == "back" {
            if s.pos.set {
                self.fail(
                    "position",
                    format!(
                        "position goes with an object address in to, not with {}",
                        s.to
                    ),
                );
            }
        } else {
            let to = self.addr("to", &s.to, true);
            if let Some((to_slide, _)) = &to {
                if ok && *to_slide != slide {
                    self.fail("to", format!("{} is on another slide than {slide}", s.to));
                } else {
                    self.check_position(&s.pos, &s.to);
                }
            }
            s.ref_ = some(to.unwrap_or_default().1);
            s.to = s.pos.v.clone();
        }
        Box::new(Reorder { slide, spec: s })
    }

    /// compile_group_create compiles object.group.
    fn compile_group_create(&mut self, mut s: GroupCreateSpec) -> Box<dyn Op> {
        let mut slide = String::new();
        if s.targets.is_empty() {
            self.fail("at", "at is empty; give the objects to group");
        }
        let mut ids = Vec::with_capacity(s.targets.len());
        let mut named: HashMap<String, usize> = HashMap::new();
        for (k, at) in s.targets.iter().enumerate() {
            let field = cli::index("at", k as i64);
            let Some((sl, id)) = self.addr(&field, at, true) else {
                ids.push(String::new());
                continue;
            };
            if !slide.is_empty() && sl != slide {
                self.fail(&field, format!("{at} is on another slide than {slide}"));
            }
            let key = format!("{sl}/{id}");
            if let Some(j) = named.get(&key) {
                self.fail(
                    &field,
                    format!("{at} is named twice (also at[{j}]); name each object once"),
                );
            } else {
                named.insert(key, k);
            }
            if slide.is_empty() {
                slide = sl;
            }
            ids.push(id);
        }
        if s.name.set {
            self.check(check_chars("name", &s.name.v));
        }
        s.targets = ids;
        self.define(&s.alias, &slide);
        Box::new(GroupCreate { slide, spec: s })
    }

    /// compile_insert compiles row.insert and column.insert.
    fn compile_insert(
        &mut self,
        at: &str,
        line: Line,
        count: Opt<i64>,
        pos: &Opt<String>,
        units: &Units,
    ) -> Box<dyn Op> {
        let (slide, target, n, count) = self.line_op(at, line, count);
        let after = self.position(pos, at);
        Box::new(LineInsert {
            slide,
            target,
            line,
            at: n,
            count,
            after,
            units: units.clone(),
        })
    }

    /// compile_delete compiles row.delete and column.delete.
    fn compile_delete(
        &mut self,
        at: &str,
        line: Line,
        count: Opt<i64>,
        units: &Units,
    ) -> Box<dyn Op> {
        let (slide, target, n, count) = self.line_op(at, line, count);
        Box::new(LineDelete {
            slide,
            target,
            line,
            at: n,
            count,
            units: units.clone(),
        })
    }
}

/// checkAdd checks that object.add names every choice DrawingML requires
/// and that it does not use fields that are not implemented.
pub(crate) fn check_add(s: &AddSpec) -> Result<()> {
    let missing = |f: &str, why: &str| Err(missing_field(f, why));
    let freeform = s.path.set || s.custom.set;
    let geom = pptx_show::geom(false, &s.geom.v);
    // What the other fields may be depends on the kind.
    const KINDS: [&str; 3] = ["shape", "connector", "picture"];
    if !KINDS.contains(&s.kind.as_str()) {
        let more = if s.kind == "table" {
            "; a table is made with table.add".into()
        } else {
            String::new()
        };
        bail!("kind: {}{more}", cli::not_a_token(&s.kind, &KINDS));
    }
    if (s.html.set || s.text_block.set) && s.kind == "connector" {
        bail!("html: connectors hold no text; add a shape");
    }
    if s.text_block.set && !s.html.set {
        return missing("html", "text_block needs a text, which html gives");
    }
    if freeform && s.kind != "shape" {
        bail!(
            "path: a freeform is a shape (kind shape); connectors are drawn by their preset; a picture takes a path with object.set"
        );
    }
    if s.kind == "picture" {
        return check_add_picture(s);
    }
    if s.picture_fields.any() {
        let name = s.picture_fields.field();
        bail!("{name}: only for pictures (kind picture)");
    }
    if freeform && s.geom.set && s.geom.v != "custom" {
        bail!("path: geom {geom} is a preset; give geom custom (or leave geom out) with a path");
    }
    if s.custom.set && !s.path.set {
        return missing(
            "path",
            "a custom geometry's path; custom gives its other lists",
        );
    }
    if s.geom.set && s.geom.v == "custom" && !s.path.set {
        return missing(
            "path",
            "the custom geometry's path, such as \"M 0 0 L 100 0 L 50 80 Z\"",
        );
    }
    if !s.geom.set && !s.path.set {
        return missing(
            "geom",
            "the preset geometry, such as rect or straight_connector1, or a path for a freeform",
        );
    }
    let t = &s.transform;
    match s.kind.as_str() {
        "shape" => {
            if pptx_derive::is_connector_preset(&s.geom.v) {
                bail!("geom: {geom} is a connector preset: use kind connector");
            }
            if !t.box_.set {
                return missing("box", "[x, y, w, h] of the new shape");
            }
            for (set, name) in [
                (s.from.set, "from"),
                (s.to.set, "to"),
                (s.start.set, "from_glue"),
                (s.end.set, "to_glue"),
                (s.first.set, "first"),
            ] {
                if set {
                    bail!("{name}: only for connectors");
                }
            }
        }
        // Pictures are checked above.
        _ => {
            if !pptx_derive::is_connector_preset(&s.geom.v) {
                bail!(
                    "geom: {} is not a connector preset (line, straight_connector1, bent_connector2 to 5, curved_connector2 to 5)",
                    q(&geom)
                );
            }
            if t.box_.set || t.rot.set || t.flip_h.set || t.flip_v.set {
                bail!("box: a connector is placed by from and to, not by box, rot or flips");
            }
            if s.fill.set && !s.fill.v.none {
                bail!(
                    "fill: a connector's fill is never drawn: only \"none\" (a:noFill, as PowerPoint writes it)"
                );
            }
            if s.non_visual.tx_box.set {
                bail!("tx_box: only for shapes");
            }
            for (end, name, glue, field) in [
                (s.from, "from", &s.start, "from_glue"),
                (s.to, "to", &s.end, "to_glue"),
            ] {
                if !end.set && (!glue.set || glue.v == "none") {
                    let why = format!("the end's point, [x, y]; not needed with {field}");
                    return missing(name, &why);
                }
            }
            if s.geom.v.starts_with("bentConnector") && !s.first.set {
                return missing(
                    "first",
                    "h or v: the direction of an elbow connector's first segment",
                );
            }
        }
    }
    Ok(())
}

/// checkAddPicture checks object.add of a picture: box and image are
/// required (where the picture goes and what it shows are the agent's
/// choices); geometry, line, crop, fit, fill
/// rectangle, locks and svg are written only when given.
pub(crate) fn check_add_picture(s: &AddSpec) -> Result<()> {
    let missing = |f: &str, why: &str| Err(missing_field(f, why));
    if !s.transform.box_.set {
        return missing("box", "[x, y, w, h] of the new picture");
    }
    if !s.picture_fields.image.set {
        return missing(
            "image",
            "a PNG, JPEG or GIF file, or an image part of the deck; an SVG goes in svg with its raster fallback in image",
        );
    }
    if s.fill.set {
        bail!("fill: a picture's fill is its image");
    }
    for (set, name) in [
        (s.from.set, "from"),
        (s.to.set, "to"),
        (s.start.set, "from_glue"),
        (s.end.set, "to_glue"),
        (s.first.set, "first"),
        (s.html.set, "html"),
        (s.text_block.set, "text_block"),
        (s.non_visual.tx_box.set, "tx_box"),
    ] {
        if set {
            bail!("{name}: not for pictures");
        }
    }
    if s.geom.set && pptx_derive::is_connector_preset(&s.geom.v) {
        let geom = pptx_show::geom(false, &s.geom.v);
        bail!("geom: {geom} is a connector preset");
    }
    Ok(())
}

impl Tx {
    /// slidePart resolves a plan's slide argument: a slide (slide3), or a
    /// slide alias ($name) bound to the slide part an earlier slide.add or
    /// slide.duplicate made, which must still be in the slide list.
    pub(crate) fn slide_part(&self, slide: &str) -> Result<String> {
        let Some(name) = slide.strip_prefix('$') else {
            return self.ws.slide_part(slide);
        };
        let e = edit::err_bad_address();
        let Some(part) = self.slide_aliases.borrow().get(name).cloned() else {
            bail!(wrap e; "{e}: alias {slide} is not bound to a slide");
        };
        if self.ws.slide_part(&part).is_err() {
            bail!(wrap e; "{e}: alias {slide} names {}, which is no longer in the presentation's slide list", edit::slide_name(&part));
        }
        Ok(part)
    }

    /// bindSlide binds the slide alias name ("" for none) to the slide part
    /// an operation made.
    pub(crate) fn bind_slide(&self, name: &str, part: &str) {
        if !name.is_empty() {
            self.slide_aliases
                .borrow_mut()
                .insert(name.to_string(), part.to_string());
        }
    }

    /// slideSpellings returns the ways a plan may spell the slide part
    /// besides its address: $name for each slide alias bound to it, in
    /// sorted order.
    pub(crate) fn slide_spellings(&self, part: &str) -> Vec<String> {
        let key = opc::part_key(part);
        self.slide_aliases
            .borrow()
            .iter()
            .filter(|(_, p)| opc::part_key(p) == key)
            .map(|(name, _)| format!("${name}"))
            .collect()
    }

    /// resolve resolves an object id (s17, s17~2 or $alias) on a slide that
    /// the operation's at holds (resolveAt).
    pub(crate) fn resolve(&self, slide: &str, id: &str) -> Result<Ref> {
        self.resolve_at("at", slide, id)
    }

    /// resolveAt resolves an object id (s17, s17~2 or $alias) on a slide
    /// that the plan field names. An address that names nothing in the deck
    /// is not_found at that field, with the address as the plan wrote it
    /// (addrNotFound).
    pub(crate) fn resolve_at(&self, field: &str, slide: &str, id: &str) -> Result<Ref> {
        self.slide_part(slide)
            .and_then(|part| self.ws.resolve_in(&part, id))
            .map_err(|err| addr_not_found(field, &written(slide, id), err))
    }
}

/// written returns an object address as a plan writes it: the alias
/// alone ($name), or the slide and the object id (slide3/s17).
pub(crate) fn written(slide: &str, id: &str) -> String {
    if id.starts_with('$') {
        id.to_string()
    } else {
        format!("{slide}/{id}")
    }
}

/// addrNotFound turns the edit layer's failure to find what addr names
/// (edit.ErrNoObject, edit.ErrBadAddress) into the contract's not_found
/// at the plan field holding it, worded with addr as the plan wrote it.
/// Any other error is returned as it is.
pub(crate) fn addr_not_found(field: &str, addr: &str, err: gostd::Error) -> gostd::Error {
    if !err.is(&edit::err_no_object()) && !err.is(&edit::err_bad_address()) {
        return err;
    }
    let msg = err.to_string();
    let mut why = msg.as_str();
    for p in [edit::err_no_object(), edit::err_bad_address()] {
        why = why.strip_prefix(&format!("{p}: ")).unwrap_or(why);
    }
    let mut e = cli::err!(
        cli::CODE_NOT_FOUND,
        field,
        "{addr} names nothing in the deck: {why}"
    )
    .with_hint(format!(
        "addresses are as `{}` shows them, such as slide3/s17",
        cli::spell("pptx", "read")
    ));
    e.cause = Some(err);
    e.into()
}

impl Tx {
    /// target resolves an object id (s17, s17~2 or $alias) on a slide, checks
    /// that it may be written, and declares it as the operation's target.
    pub(crate) fn target(&self, slide: &str, id: &str) -> Result<Rc<Handle>> {
        let r = self.writable(slide, id)?;
        self.ws
            .target(&r)
            .map_err(|e| refuse_at("at", &r.string(), e))
    }
}

gostd::sentinel! {
    /// ErrReadOnlyObject is returned when an operation would write an object
    /// the design shows read-only: graphic frames (charts, tables, SmartArt,
    /// OLE objects) and content parts (ink).
    pub fn err_read_only_object = "the object is read-only"
}

/// readOnlyKinds are the "other" object kinds of the design's Objects
/// table, read-only: id, kind, bounds and raw XML.
pub(crate) fn read_only_kind(kind: &str) -> Option<&'static str> {
    match kind {
        "graphicFrame" => Some("a graphic frame (chart, table, SmartArt or OLE object)"),
        "contentPart" => Some("a content part (ink)"),
        _ => None,
    }
}

impl Tx {
    /// writable resolves an object id that an operation will write (set,
    /// move, delete, duplicate, reorder, text) and refuses objects the design
    /// shows read-only. It runs when the operation resolves its target,
    /// before the operation changes anything; a plan is all or nothing, so a
    /// refusal writes nothing. (Kinds are known only against the working
    /// state, since aliases bind during the plan, so Compile cannot check
    /// them.) Objects named only as a glue end or a reorder anchor are not
    /// written and are not refused.
    pub(crate) fn writable(&self, slide: &str, id: &str) -> Result<Ref> {
        let r = self.resolve(slide, id)?;
        let kind = self
            .ws
            .kind(&r)
            .map_err(|e| refuse_at("at", &r.string(), e))?;
        if let Some(what) = read_only_kind(&kind) {
            let e = err_read_only_object();
            let e = errorf!(wrap e; "{e}: {r} is {what}, which is read-only (id, kind, bounds and raw XML are shown; nothing is written)");
            return Err(refuse_at("at", "", e));
        }
        Ok(r)
    }

    /// bind binds a plan alias to ref.
    pub(crate) fn bind(&self, alias: &Opt<String>, ref_: &Ref) -> Result<()> {
        if !alias.set {
            return Ok(());
        }
        let Some(a) = edit::parse_alias(&format!("${}", alias.v)) else {
            bail!("alias {}: letters, digits, _ and - only", q(&alias.v));
        };
        self.ws.bind(&a, ref_)
    }
}

/// SetTransform is object.set restricted to the transform: each written
/// field of Transform replaces the object's slide-space value; the others
/// keep the value shown. Writing the value shown is a no-op that touches
/// no XML.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetTransform {
    pub slide: String,
    pub target: String,
    pub units: Units,
    pub transform: Transform,
}

impl Op for SetTransform {
    fn name(&self) -> String {
        "object.set".into()
    }

    /// apply writes the transform fields given, leaving the others as shown.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let h = t.target(&self.slide, &self.target)?;
        set_transform(&h, &self.units, self.transform)
            .map_err(|e| refuse_at(self.transform.field(), "", e))
    }
}

impl Transform {
    /// field returns the first transform field set (box, rot, flip_h,
    /// flip_v), the field a failure to write the transform is reported at.
    pub(crate) fn field(self) -> &'static str {
        if self.box_.set {
            "box"
        } else if self.rot.set {
            "rot"
        } else if self.flip_h.set {
            "flip_h"
        } else {
            "flip_v"
        }
    }
}

impl Transform {
    /// any reports whether any transform field is given.
    pub(crate) fn any(self) -> bool {
        self.box_.set || self.rot.set || self.flip_h.set || self.flip_v.set
    }

    /// over returns x with the fields given in their place, lengths from
    /// units u. Any number of degrees is taken modulo 360: read shows a
    /// rotation in [0, 360), and that is what is stored.
    fn over(self, mut x: pptx_derive::Xfrm, u: &Units) -> pptx_derive::Xfrm {
        if self.box_.set {
            [x.x, x.y, x.w, x.h] = self.box_.v.map(|v| u.to_emu(v));
        }
        if self.rot.set {
            x.rot = geom::norm_deg(self.rot.v);
        }
        if self.flip_h.set {
            x.flip_h = self.flip_h.v;
        }
        if self.flip_v.set {
            x.flip_v = self.flip_v.v;
        }
        x
    }
}

/// transformHeld reports whether the object already shows the transform
/// fields tf sets (box, rotation, flips), so that writing them is a
/// no-op; false when its transform cannot be read.
pub(crate) fn transform_held(h: &Handle, u: &Units, tf: Transform) -> bool {
    let c = prop::transform(u);
    (c.read)(h, 0)
        .get()
        .is_some_and(|cur| (c.show)(&cur) == (c.show)(&tf.over(cur, u)))
}

/// setTransform writes the given box, rotation, or flips, keeping unset fields as shown.
pub(crate) fn set_transform(h: &Handle, u: &Units, tf: Transform) -> Result<()> {
    if !tf.any() {
        return Ok(());
    }
    // A rotation or flip the file stores wrong does not block setting it.
    let setting: Vec<&str> = [
        ("flipH", tf.flip_h.set),
        ("flipV", tf.flip_v.set),
        ("rot", tf.rot.set),
    ]
    .into_iter()
    .filter(|x| x.1)
    .map(|x| x.0)
    .collect();
    prop::drop_invalid(h, &setting)?;
    let c = prop::transform(u);
    let cur = (c.read)(h, 0);
    if !cur.ok() && !tf.box_.set {
        let e = prop::err_not_derived();
        bail!(wrap e; "{}: {e}: {}", h.ref_(), cur.reason());
    }
    // With no transform at all (a new object), the box is given and an
    // unset rotation or flip is the schema default: absent.
    let want = tf.over(cur.get().unwrap_or_default(), u);
    prop::set(h, &c, &want).map_err(|e| errorf!(wrap e; "{}: {e}", h.ref_()))
}

/// Move is object.move: translate by DX, DY (in Units) applied to the
/// exact stored EMU.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Move {
    pub slide: String,
    pub target: String,
    pub units: Units,
    pub dx: f64,
    pub dy: f64,
}

impl Op for Move {
    fn name(&self) -> String {
        "object.move".into()
    }

    /// apply moves the target object by the operation's dx and dy in its units.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let r = t.placed(&self.slide, &self.target)?;
        let h =
            t.ws.target(&r)
                .map_err(|e| refuse_at("at", &r.string(), e))?;
        let u = &self.units;
        prop::move_(
            &h,
            &prop::transform(u),
            u.to_emu(self.dx),
            u.to_emu(self.dy),
        )
        .map_err(|e| refuse_at("at", &h.ref_().string(), e))
    }
}

/// Delete is object.delete: remove an object (a group with its children).
/// Connectors glued to it are left as they are; the edit result reports
/// them as dangling_glue. Media its pictures used and nothing else refers
/// to is removed with their relationships.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Delete {
    pub slide: String,
    pub target: String,
}

impl Op for Delete {
    fn name(&self) -> String {
        "object.delete".into()
    }

    /// apply removes the target object and releases its pictures' unused media.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let r = t.placed(&self.slide, &self.target)?;
        // The media the object's pictures embed (a group's included) is
        // released as an image replace releases it: the relationship when no
        // attribute in the slide uses its id any more, the part when no
        // relationship targets it.
        let rids = t.ws.target(&r).map(|h| t.embedded(&h)).unwrap_or_default();
        t.ws.remove_object(&r)
            .map_err(|e| refuse_at("at", &r.string(), e))?;
        t.release(&r.part(), &rids)
    }
}

/// Reorder is object.reorder: move an object to the front or back of its
/// container (the slide, or its group), or immediately before (behind) or
/// after (in front of) another object in the same container.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Reorder {
    pub slide: String,
    pub spec: ReorderSpec,
}

impl Op for Reorder {
    fn name(&self) -> String {
        "object.reorder".into()
    }

    /// apply moves the target object to the requested position in its container.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let r = t.placed(&self.slide, &self.spec.target)?;
        let at = match self.spec.to.as_str() {
            "front" => edit::front(),
            "back" => edit::back(),
            to => {
                let other = t.resolve_at("to", &self.slide, &self.spec.ref_.v)?;
                let at = if to == "before" {
                    edit::before(&other)
                } else {
                    edit::after(&other)
                };
                return t
                    .ws
                    .move_object(&r, &at)
                    .map_err(|e| refuse_at("to", "", e));
            }
        };
        t.ws.move_object(&r, &at)
            .map_err(|e| refuse_at("at", "", e))
    }
}

/// Duplicate is object.duplicate: copy an object on the same slide,
/// immediately in front of the original in the same container, with new
/// ids and creation ids (pictures share their media), then move the copy
/// by dx, dy when given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Duplicate {
    pub slide: String,
    pub units: Units,
    pub spec: DuplicateSpec,
}

impl Op for Duplicate {
    fn name(&self) -> String {
        "object.duplicate".into()
    }

    /// apply duplicates the target object in front of it, then offsets the copy when requested.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let r = t.placed(&self.slide, &self.spec.target)?;
        let ids = t.ids();
        let cp =
            t.ws.duplicate_object(&r, &mut || ids.guid())
                .map_err(|e| refuse_at("at", &r.string(), e))?;
        let held = t.ws.hold_objects(&cp.part());
        t.mark_made(&cp, true);
        drop(held);
        if !t.stale_pictures.borrow().is_empty() {
            let pairs = t.ws.copied_objects(&r, &cp)?;
            let copies = pairs
                .iter()
                .map(|(from, to)| (from.string(), to.string()))
                .collect();
            t.copy_stale_pictures(&copies);
        }
        t.bind(&self.spec.alias, &cp)?;
        if self.spec.name.set {
            let h = t.ws.target(&cp)?;
            prop::set(&h, &prop::name(), &self.spec.name.v)
                .map_err(|e| refuse_at("name", &format!("the copy {cp}"), e))?;
        }
        let (dx, dy) = (self.spec.dx, self.spec.dy);
        if dx.set || dy.set {
            let h = t.ws.target(&cp)?;
            let u = &self.units;
            prop::move_(&h, &prop::transform(u), u.to_emu(dx.v), u.to_emu(dy.v)).map_err(|e| {
                refuse_at(
                    if dx.set { "dx" } else { "dy" },
                    &format!("the copy {cp}"),
                    e,
                )
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_faults_name_the_attribute_or_element() {
        assert_eq!(
            html_attr("html: attribute data-foo on <p>"),
            Some("data-foo")
        );
        assert_eq!(html_attr("attribute \"x\", attribute y2."), Some("y2"));
        assert_eq!(html_attr("no attribute"), None);
        assert_eq!(html_element("html: element <div> is not"), Some("div"));
        assert_eq!(html_element("element <a b>, element <h1>"), Some("h1"));
    }

    #[test]
    fn unresolved_addresses_are_not_found() {
        let e = edit::err_no_object();
        let e = addr_not_found(
            "to",
            &written("slide3", "s9"),
            errorf!(wrap e; "{e}: slide3 has no s9"),
        );
        let c = e.downcast_ref::<cli::Error>().expect("a cli error");
        assert_eq!(
            (c.code.as_str(), c.path.as_str()),
            (cli::CODE_NOT_FOUND, "to")
        );
        assert_eq!(
            c.message,
            "slide3/s9 names nothing in the deck: slide3 has no s9"
        );
        assert!(e.is(&edit::err_no_object()));
        // What is placed already keeps its place.
        assert!(refuse_at("at", "slide3/s9", e.clone()).same(&e));
        assert_eq!(written("slide3", "$box"), "$box");
    }
}
