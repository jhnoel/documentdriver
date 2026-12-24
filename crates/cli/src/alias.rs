//! Aliases of spelling: other names of what a plan and a command line have.
//! One is replaced by the standard name before anything else reads the plan
//! or the command line, so that nothing after it, results and errors
//! included, knows that it was there.
use crate::*;
use gostd::fmt::q;
use std::collections::HashMap;
use std::rc::Rc;

/// What an alias is another name of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Operation,
    /// A field of an operation, of an object in one, or of the plan.
    Field,
    /// An enumerated value of a field or a flag.
    Value,
    /// A flag of a command. The standard name may give its value
    /// (`format=text`): the alias is then a flag without one.
    Flag,
    Command,
    /// A form of an address. The code that reads the address takes it: the
    /// row lists it, with an example of each form.
    Address,
}

/// One row of a format's table of aliases: another name, in the place where
/// its meaning is certain.
#[derive(Clone, Copy, Debug)]
pub struct Alias {
    pub of: Of,
    /// Where it stands: for a field the operation (`row.insert`) or the
    /// field that holds the object (`line`), or `plan`; for a value its
    /// field or flag (`--kind`); for a flag its command. Empty is anywhere.
    pub within: &'static str,
    /// The only operation a value's row holds in; empty is every one.
    pub op: &'static str,
    pub name: &'static str,
    pub standard: &'static str,
    /// Where the name comes from: `0.4.1`, the release that had it; another
    /// format; `trials`, that agents wrote it.
    pub from: &'static str,
}

/// A row for the name of an operation.
pub const fn op_alias(name: &'static str, standard: &'static str, from: &'static str) -> Alias {
    row(Of::Operation, "", name, standard, from)
}

/// A row for a field within an operation, or an object by its field.
pub const fn field_alias(
    within: &'static str,
    name: &'static str,
    standard: &'static str,
    from: &'static str,
) -> Alias {
    row(Of::Field, within, name, standard, from)
}

/// A row for an enumerated value of the field or flag within.
pub const fn value_alias(
    within: &'static str,
    name: &'static str,
    standard: &'static str,
    from: &'static str,
) -> Alias {
    row(Of::Value, within, name, standard, from)
}

/// A row for an enumerated value of the field within of the operation op
/// alone: for a name that would mean something else in another.
pub const fn value_alias_in(
    op: &'static str,
    within: &'static str,
    name: &'static str,
    standard: &'static str,
    from: &'static str,
) -> Alias {
    Alias {
        op,
        ..row(Of::Value, within, name, standard, from)
    }
}

/// A row for a flag of the command within.
pub const fn flag_alias(
    within: &'static str,
    name: &'static str,
    standard: &'static str,
    from: &'static str,
) -> Alias {
    row(Of::Flag, within, name, standard, from)
}

/// A row for the name of a command.
pub const fn command_alias(
    name: &'static str,
    standard: &'static str,
    from: &'static str,
) -> Alias {
    row(Of::Command, "", name, standard, from)
}

/// A row for a form of the address of what within is: an example of it, and
/// the same address in the standard form.
pub const fn address_alias(
    within: &'static str,
    name: &'static str,
    standard: &'static str,
    from: &'static str,
) -> Alias {
    row(Of::Address, within, name, standard, from)
}

/// A row of any kind.
const fn row(
    of: Of,
    within: &'static str,
    name: &'static str,
    standard: &'static str,
    from: &'static str,
) -> Alias {
    Alias {
        of,
        within,
        op: "",
        name,
        standard,
        from,
    }
}

/// The standard name that the table gives for name within; for a value, in
/// the operation op.
pub(crate) fn alias(
    table: &[Alias],
    of: Of,
    (op, within): (&str, &str),
    name: &str,
) -> Option<&'static str> {
    let spelt = spelling(name);
    let rows = table
        .iter()
        .filter(|a| a.of == of && (a.name == name || a.name == spelt));
    let mut rows = rows
        .filter(|a| (a.within.is_empty() || a.within == within) && (a.op.is_empty() || a.op == op));
    rows.next().map(|a| a.standard)
}

/// A name in the spelling that every name has: snake_case, with `_` for
/// `-` (flipH and flip-h are flip_h).
pub(crate) fn spelling(name: &str) -> String {
    snake(&name.replace('-', "_"))
}

/// The one of names that name is: itself, the one the table gives, or the
/// only one of the same spelling. place is as for [`alias`].
pub(crate) fn standard<'a>(
    table: &[Alias],
    of: Of,
    place: (&str, &str),
    name: &str,
    names: impl Iterator<Item = &'a str> + Clone,
) -> Option<&'a str> {
    if let Some(n) = names.clone().find(|n| *n == name) {
        return Some(n);
    }
    if let Some(s) = alias(table, of, place, name)
        && let Some(n) = names.clone().find(|n| *n == s)
    {
        return Some(n);
    }
    let spelt = spelling(name);
    let mut same = names.filter(|n| spelling(n) == spelt);
    same.next().filter(|_| same.next().is_none())
}

/// The name of an operation, as the table or its spelling gives it.
pub(crate) fn standard_op(table: &[Alias], name: &str) -> String {
    match alias(table, Of::Operation, ("", ""), name) {
        Some(standard) => standard.into(),
        None => spelling(name),
    }
}

/// The grammar of a format's plans.
#[derive(Clone, Copy)]
pub struct Grammar<'a> {
    /// The plan's fields besides those every plan has, each with its values
    /// when they are enumerated.
    pub settings: &'a [(&'a str, &'a [&'a str])],
    /// The format's aliases.
    pub aliases: &'static [Alias],
    /// The operations it does not have that people look for.
    pub no_ops: &'static [NoOp],
    /// The fields of the operation of a name, None when there is none.
    pub fields: &'a dyn Fn(&str) -> Option<Vec<FieldDoc>>,
}

/// The aliases of a plan being replaced.
pub(crate) struct Standards<'a> {
    grammar: Grammar<'a>,
    /// The fields of the operations met.
    fields: HashMap<String, Option<Rc<Vec<FieldDoc>>>>,
    /// The EMU in the plan's unit of length.
    pub(crate) unit: f64,
}

impl<'a> Standards<'a> {
    /// The replacing of aliases in a plan of grammar, whose lengths are in
    /// points until it says otherwise.
    pub(crate) fn new(grammar: Grammar<'a>) -> Self {
        let fields = HashMap::new();
        let unit = unit_emu("pt");
        Self {
            grammar,
            fields,
            unit,
        }
    }

    /// The operation v of the standard name with standard names in it.
    pub(crate) fn op(
        &mut self,
        d: &mut Decoder,
        v: &Rc<Value>,
        path: &str,
        name: &str,
    ) -> Rc<Value> {
        let made = self.fields.get(name).cloned().unwrap_or_else(|| {
            let made = (self.grammar.fields)(name).map(Rc::new);
            self.fields.insert(name.to_string(), made.clone());
            made
        });
        let object = made.and_then(|fields| self.object(d, v, path, (name, name), &fields));
        object.map_or_else(|| v.clone(), Rc::new)
    }

    /// The object v, whose fields are fields, with standard names; None when
    /// it has no others. place is the operation, and what holds the fields.
    fn object(
        &self,
        d: &mut Decoder,
        v: &Value,
        path: &str,
        place: (&str, &str),
        fields: &[FieldDoc],
    ) -> Option<Value> {
        let table = self.grammar.aliases;
        let mut made: Option<Value> = None;
        for (i, m) in v.members.iter().enumerate() {
            let names = fields.iter().map(own_name);
            let Some(name) = standard(table, Of::Field, place, &m.key, names) else {
                continue;
            };
            let at = join(path, name);
            let one = made.as_ref().unwrap_or(v);
            let twice = one
                .members
                .iter()
                .enumerate()
                .find(|(k, o)| *k != i && o.key == name);
            if m.key != name
                && let Some((_, other)) = twice
            {
                let written = &v.members.iter().find(|o| o.key_off == other.key_off);
                let first = written.map_or(name, |o| o.key.as_str());
                let message = format!(
                    "{} and {} are the same field: give one",
                    q(first),
                    q(&m.key)
                );
                d.fail(CODE_INVALID_PLAN, &at, &*m.value, message);
                continue;
            }
            let field = fields.iter().find(|f| own_name(f) == name);
            let value = field.and_then(|f| self.value(d, &m.value, &at, (place.0, name), f));
            if m.key != name || value.is_some() {
                let m = &mut made.get_or_insert_with(|| v.clone()).members[i];
                m.key = name.to_string();
                m.value = value.map_or_else(|| m.value.clone(), Rc::new);
            }
        }
        made
    }

    /// The value v of the field f with standard names; None when it has no
    /// others. place is the operation and the field.
    fn value(
        &self,
        d: &mut Decoder,
        v: &Value,
        path: &str,
        place: (&str, &str),
        f: &FieldDoc,
    ) -> Option<Value> {
        match v.kind {
            Kind::String => {
                if let Some(n) = d.plain_length(v, path, &f.type_, self.unit) {
                    return Some(n);
                }
                let values = f.values();
                let s = standard(self.grammar.aliases, Of::Value, place, &v.str, values)?;
                (s != v.str).then(|| Value {
                    str: s.to_string(),
                    ..v.clone()
                })
            }
            Kind::Object if !f.fields.is_empty() => self.object(d, v, path, place, &f.fields),
            // Only a list of objects, enumerated values or lengths is walked: a
            // list of anything else can be long.
            Kind::Array
                if !f.fields.is_empty() || !f.enum_.is_empty() || lists_lengths(&f.type_) =>
            {
                let mut made: Option<Value> = None;
                for (i, item) in v.items.iter().enumerate() {
                    let at = index(path, i as i64);
                    if let Some(item) = self.value(d, item, &at, place, f) {
                        made.get_or_insert_with(|| v.clone()).items[i] = Rc::new(item);
                    }
                }
                made
            }
            _ => None,
        }
    }

    /// The standard name of the plan's field key.
    pub(crate) fn setting(&self, key: &str) -> Option<&str> {
        let names = ["ops", "base"].into_iter();
        let names = names.chain(self.grammar.settings.iter().map(|s| s.0));
        standard(self.grammar.aliases, Of::Field, ("", "plan"), key, names)
    }

    /// The value v of the plan's field name with the standard name of an
    /// enumerated value.
    pub(crate) fn setting_value(&self, name: &str, v: &Rc<Value>) -> Rc<Value> {
        let values = self.grammar.settings.iter().find(|s| s.0 == name);
        let values = values.map_or(&[][..], |s| s.1).iter().copied();
        match standard(self.grammar.aliases, Of::Value, ("", name), &v.str, values) {
            Some(s) if v.kind == Kind::String && s != v.str => Rc::new(Value {
                str: s.to_string(),
                ..(**v).clone()
            }),
            _ => v.clone(),
        }
    }
}

impl FieldDoc {
    /// The values the field lists: its enumerated ones, or the words its
    /// type names, as `small|medium|large or object` does.
    pub fn values(&self) -> impl Iterator<Item = &str> + Clone {
        let words = self.type_.split(" or ");
        let words = words
            .filter(|part| part.contains('|') && !part.contains('"'))
            .flat_map(|part| part.split('|'));
        self.enum_.iter().map(String::as_str).chain(words)
    }
}

/// A field's name without the path of the object it is in.
fn own_name(f: &FieldDoc) -> &str {
    f.name.rsplit('.').next().unwrap_or_default()
}

/// What `help aliases` prints: every row of the format's table.
pub(crate) fn aliases_help(tool: &str, table: &[Alias]) -> String {
    let mut b = format!(
        "Other names that {tool} takes for the ones help shows. A name may also be
written in other case or with - for _ (flipH and flip-h are flip_h), and a
flag with _ for -. Results show the standard names only.\n"
    );
    for (of, title) in [
        (Of::Command, "commands"),
        (Of::Flag, "flags"),
        (Of::Operation, "operations"),
        (Of::Field, "fields"),
        (Of::Value, "values"),
        (Of::Address, "addresses"),
    ] {
        let rows: Vec<&Alias> = table.iter().filter(|a| a.of == of).collect();
        if rows.is_empty() {
            continue;
        }
        b += &format!("\n{title}:\n");
        for a in rows {
            let dashes = if of == Of::Flag { "--" } else { "" };
            let place = match (of, a.within) {
                (_, "") => String::new(),
                (Of::Value | Of::Address, field) if a.op.is_empty() => format!(" ({field})"),
                (Of::Value | Of::Address, field) => format!(" ({} {field})", a.op),
                (Of::Flag, command) => format!(" (of {command})"),
                (_, holder) => format!(" (in {holder})"),
            };
            let standard = a.standard.replacen('=', " ", 1);
            let left = format!("{dashes}{}{place}", a.name);
            b += &format!("  {left:<40} {dashes}{standard}\n");
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &[Alias] = &[
        op_alias("shape.add", "object.add", "trials"),
        field_alias("line", "w", "width", "0.4.1"),
        field_alias("plan", "mode", "units", "trials"),
        value_alias("valign", "ctr", "middle", "pptx"),
        value_alias_in("object.add", "valign", "start", "top", "trials"),
        value_alias_in("object.set", "valign", "end", "top", "trials"),
        value_alias_in("object.add", "dash", "dots", "dot", "trials"),
        value_alias("size", "med", "medium", "0.4.1"),
    ];

    /// The fields of the only operation.
    fn fields(op: &str) -> Option<Vec<FieldDoc>> {
        let words = |words: &[&str]| words.iter().map(|s| s.to_string()).collect();
        let line = vec![
            field_doc("width", "number", ""),
            FieldDoc {
                enum_: words(&["long_dash", "dot"]),
                ..field_doc("dash", "string", "")
            },
        ];
        (op == "object.add").then(|| {
            vec![
                field_doc("w", "number", ""),
                field_doc("flip_h", "boolean", ""),
                field_doc("size", "small|medium or object", ""),
                field_doc("line", "object", "").holding("Line", line.clone()),
                field_doc("lines", "list of object", "").holding("Line", line.clone()),
                FieldDoc {
                    enum_: words(&["top", "middle"]),
                    ..field_doc("valign", "string", "")
                },
            ]
        })
    }

    /// The plan as the formats see it, or its first fault.
    fn plan(text: &str) -> String {
        let grammar = Grammar {
            settings: &[("units", &["pt", "in"])],
            aliases: TABLE,
            no_ops: &[],
            fields: &fields,
        };
        let (env, d) = parse_plan(text.as_bytes(), &grammar);
        if let Some(e) = d.errs().first() {
            return e.to_string();
        }
        let env = env.unwrap();
        let mut b = env.names.join(",");
        for (k, v) in &env.settings {
            b += &format!(" {k}={}", v.str);
        }
        for op in &env.ops {
            show(op, &mut b);
        }
        b
    }

    fn show(v: &Value, b: &mut String) {
        for m in &v.members {
            *b += &format!(" {}", m.key);
            if m.value.kind == Kind::String && m.key != "op" {
                *b += &format!("={}", m.value.str);
            }
            show(&m.value, b);
        }
        v.items.iter().for_each(|i| show(i, b));
    }

    #[test]
    fn a_row_of_one_operation_names_it() {
        let help = aliases_help("docx", TABLE);
        for want in ["  ctr (valign) ", "  start (object.add valign) "] {
            assert!(help.contains(want), "{help}");
        }
    }

    #[test]
    fn aliases_become_standard() {
        for (ops, want) in [
            (r#"{"op":"object.add","w":1}"#, "object.add op w"),
            (r#"{"op":"shape.add","flipH":true}"#, "object.add op flip_h"),
            (
                r#"{"op":"Object.Add","flip-h":true}"#,
                "object.add op flip_h",
            ),
            (
                r#"{"op":"object.add","line":{"w":1,"dash":"longDash"}}"#,
                "object.add op line width dash=long_dash",
            ),
            (
                r#"{"op":"object.add","lines":[{"width":1},{"dash":"longDash"}]}"#,
                "object.add op lines width dash=long_dash",
            ),
            (
                r#"{"op":"object.add","size":"med"}"#,
                "object.add op size=medium",
            ),
            (
                r#"{"op":"object.add","valign":"ctr"}"#,
                "object.add op valign=middle",
            ),
            (
                r#"{"op":"object.add","valign":"start"}"#,
                "object.add op valign=top",
            ),
            (
                r#"{"op":"object.add","valign":"end"}"#,
                "object.add op valign=end",
            ),
            (
                r#"{"op":"object.add","lines":[{"dash":"dots"}]}"#,
                "object.add op lines dash=dot",
            ),
            (
                r#"{"op":"object.add","valign":"TOP"}"#,
                "object.add op valign=top",
            ),
            (
                r#"{"op":"object.add","valign":"up"}"#,
                "object.add op valign=up",
            ),
            (r#"{"op":"object.add","ctr":1}"#, "object.add op ctr"),
            (r#"{"op":"no.such","flipH":1}"#, "no.such op flipH"),
            (
                r#"{"op":"object.add","line":{"w":1,"width":2}}"#,
                r#"invalid_plan ops[0].line.width: "width" and "w" are the same field: give one"#,
            ),
            (
                r#"{"op":"object.add","flipH":1,"flip-h":2}"#,
                r#"invalid_plan ops[0].flip_h: "flipH" and "flip-h" are the same field: give one"#,
            ),
        ] {
            assert_eq!(plan(&format!(r#"{{"ops":[{ops}]}}"#)), want, "{ops}");
        }
        let ops = r#""ops":[{"op":"object.add"}]"#;
        assert_eq!(
            plan(&format!(r#"{{"Units":"IN",{ops}}}"#)),
            "object.add units=in op"
        );
        assert_eq!(
            plan(&format!(r#"{{"mode":"pt",{ops}}}"#)),
            "object.add units=pt op"
        );
        assert_eq!(
            plan(&format!(r#"{{"mode":"pt","units":"pt",{ops}}}"#)),
            r#"invalid_plan units: "mode" and "units" are the same field: give one"#
        );
    }
}
