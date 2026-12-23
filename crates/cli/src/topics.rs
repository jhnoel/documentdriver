//! The help topics every format has, with the same text in each. What only
//! one format can say (the settings of its plans, the forms of its
//! addresses, its cell values) follows the shared text.
use crate::*;

/// The topics of every format, in the order help lists them.
pub const TOPICS: [&str; 7] = [
    "addresses",
    "aliases",
    "errors",
    "plans",
    "results",
    "schema",
    "values",
];

/// The shared page of a topic for the format of app; None when the topic is
/// none of [`TOPICS`].
pub fn shared(app: &App, topic: &str) -> Option<String> {
    Some(match topic {
        "addresses" => addresses(app),
        "aliases" => aliases_help(&app.tool, app.aliases),
        "errors" => errors(app),
        "plans" => plans(app),
        "results" => results(app),
        "schema" => plan_schema(app),
        "values" => values(app),
        _ => return None,
    })
}

/// The settings of the format's plans.
pub(crate) fn settings(app: &App) -> Vec<FieldDoc> {
    app.settings.map_or_else(Vec::new, |f| f())
}

/// `help plans`: the envelope and what holds for every plan.
fn plans(app: &App) -> String {
    let mut b = format!(
        "A plan is one JSON object: settings for the whole plan, then the operations.\n\n  {}\n\nfields:\n",
        app.guide.sketch()
    );
    let mut fields = plan_fields();
    fields.extend(settings(app));
    b += &fields_help(&fields);
    b += "
The operations run in order, each on the document as the ones before left it.
When one fails, nothing is written. An unknown field, a field given twice and
null are errors: leave a field out to keep what is there.

fields that mean the same in every operation:
  at          what the operation acts on, inserts beside, or adds into
  position    before or after; with at, or with to
  to          where something moved, copied or added goes
  as          a name for what the operation makes; later operations write $name
  select      the exact text meant inside at; occurrence (from 1) picks one of
              several matches, \"all\": true takes them all
  with        the new text, plain; html is new content with formatting
  name        the name to give

";
    b += &format!(
        "apply --dry-run checks a plan and shows what it would change. base, the hash\nread shows, makes a plan fail when the document is no longer the one it was\nwritten for. {} lists the operations;\n{} prints the JSON Schema of a plan.\n",
        spell(&app.tool, "help ops"),
        spell(&app.tool, "help schema"),
    );
    b
}

/// `help addresses`: how an address is made and how text is selected.
fn addresses(app: &App) -> String {
    let mut b = String::from(
        "An address names one thing in one document. Take it from what read or find
shows (id, at); do not make one up or count one.

  - Parts of an address are joined with /, a kind and its number or name with :.
  - An id or a name stored in the file stays when other things change: slide3
    is slide3 wherever the slide moves, and is not the third slide.
  - A counted address (row:2, table:1) starts at 1 and is a place in the
    document as it is when the operation runs: after a row is inserted before
    row 2, the old row 2 is row:3.
  - ~2 after an id names the second thing with that same id.
  - $name is what an earlier operation of the plan made, by its as; what may
    follow the thing's address may follow it: $t/row:1.
  - An address that is not of its form is invalid_operation (usage at a
    flag); one that names nothing is not_found, and the hint lists
    what there is.

select picks text inside at: exact, with upper and lower case, as find's text
shows it. A line break is \\n, a tab \\t, an equation or other object U+FFFC.
One match needs nothing more. Several need occurrence (1 is the first) or
\"all\": true, else the error is ambiguous. Without select the whole of at is
meant.
",
    );
    if takes_document(&app.op_docs.map_or_else(Vec::new, |f| f())) {
        b += "\nIn text.replace, at \"document\" is all the text find searches, in find's order.\n";
    }
    if !app.guide.addresses.is_empty() {
        b += &format!("\nIn {}:\n{}\n", app.tool, app.guide.addresses);
    }
    b
}

/// `help values`: the forms of values in plans and results.
fn values(app: &App) -> String {
    let docs = app.op_docs.map_or_else(Vec::new, |f| f());
    let units = settings(app).into_iter().find(|f| f.name == "units");
    let mut b = String::from(
        "A plan takes a value in the form read shows it in.

  lengths     numbers, in points: 72 to an inch, 28.35 to a centimetre.
",
    );
    if docs.iter().any(|d| has_length(&d.fields)) {
        b += "              A plan may write the unit: \"2cm\", \"20mm\", \"0.5in\", \"12pt\".\n";
    }
    if let Some(f) = units {
        b += &format!(
            "              units, in a plan or as --units, makes them {} instead.\n",
            f.enum_.last().map_or("", String::as_str)
        );
    }
    b += "  boxes       [x, y, width, height]; a point is [x, y]. x and y are from the
              top left corner, y down.
  names       one of a list of values is written as the operation's help
              shows it.
  numbers     plain JSON numbers, not \"12\"; true and false for yes and no.
  text        plain text in with, text and select; HTML only in html.
  links       http, https, mailto or tel, the whole URL, or a place in the
              document.
  nothing     leave the field out. null is refused where help does not name it.
";
    b
}

/// Reports whether text.replace takes the whole document, as its at says.
fn takes_document(ops: &[OpDoc]) -> bool {
    ops.iter()
        .filter(|op| op.name == "text.replace")
        .flat_map(|op| &op.fields)
        .any(|f| f.name == "at" && f.doc.contains("\"document\""))
}

/// Reports whether a field, at any depth, takes a length with its unit.
fn has_length(fields: &[FieldDoc]) -> bool {
    fields
        .iter()
        .any(|f| f.type_.contains("length") || has_length(&f.fields))
}

/// `help results`: what every result holds.
fn results(app: &App) -> String {
    format!(
        "A command prints one JSON object on one line; --pretty indents it. Ignore
keys you do not know.

every result:
  format      {tool}
  base        the hash of the file read
  notes       read and find: what was left out or could not be read, each
              {{\"at\", \"reason\"}}; [] means the output is complete
  truncated   the output was cut: where to go on reading
  id, at      id is an entry's own address, at the address of what it is about

apply prints:
  saved       the file written; absent on a dry run or when nothing changed
  dry_run     true when nothing was to be written
  new_base    the hash of the file written: the base of the next plan
  aliases     each as name and the address it got
  changed     everything the plan made or changed, as it is now, in the form
              read shows it. --changed ids gives the addresses alone
  deleted     the addresses of what the plan removed
  hazards     what is wrong with the document or may surprise its reader, each
              {{\"kind\", \"at\", \"detail\"}}; \"new\": true when the plan brought it
  parts       the parts of the file whose bytes differ; [] when nothing changed

changed is read back from the document: compare it with what was asked. A field
that cannot be told is left out, not guessed.
",
        tool = app.tool,
    )
}

/// One of the codes of errors, for the reference.
pub struct ErrorCode {
    pub code: &'static str,
    /// When an error has it.
    pub when: &'static str,
    /// What usually helps.
    pub then: &'static str,
}

/// The codes of errors, in the order the constants have.
pub const ERROR_CODES: [ErrorCode; 14] = [
    ErrorCode {
        code: CODE_USAGE,
        when: "the command line is wrong",
        then: "correct the argument or flag in path",
    },
    ErrorCode {
        code: CODE_IO,
        when: "a file named cannot be read or written",
        then: "check the file's name",
    },
    ErrorCode {
        code: CODE_INVALID_JSON,
        when: "the plan is not JSON, or has a key twice",
        then: "correct the text at span",
    },
    ErrorCode {
        code: CODE_INVALID_PLAN,
        when: "an unknown operation or field, one missing, a wrong type",
        then: "see the operation's help",
    },
    ErrorCode {
        code: CODE_INVALID_OPERATION,
        when: "a value of the right type breaks a rule",
        then: "correct the field in path",
    },
    ErrorCode {
        code: CODE_INVALID_DOCUMENT,
        when: "the file is no such document, or is too broken or too large",
        then: "use another file",
    },
    ErrorCode {
        code: CODE_STALE_BASE,
        when: "the document is not the one the plan was written for",
        then: "read it again and write the plan again",
    },
    ErrorCode {
        code: CODE_NOT_FOUND,
        when: "an address, a $name or a select text names nothing",
        then: "take it from read or find",
    },
    ErrorCode {
        code: CODE_AMBIGUOUS,
        when: "a name or select has several matches; matches says how many",
        then: "add occurrence or all",
    },
    ErrorCode {
        code: CODE_REFUSED_IN_MODE,
        when: "docx: this cannot be a tracked change",
        then: "change_mode direct, if that is allowed",
    },
    ErrorCode {
        code: CODE_UNREADABLE_TARGET,
        when: "what the operation acts on is too broken to edit",
        then: "act on something else; the rest can be edited",
    },
    ErrorCode {
        code: CODE_OPERATION_FAILED,
        when: "the operation does not apply to this document",
        then: "see message, and refuses in the operation's help",
    },
    ErrorCode {
        code: CODE_INVALID_OUTPUT,
        when: "the plan would break the document; detail says how",
        then: "use another operation or value",
    },
    ErrorCode {
        code: CODE_INTERNAL,
        when: "a fault of the program",
        then: "report it",
    },
];

/// `help errors`: the errors object and its codes.
fn errors(app: &App) -> String {
    let mut b = format!(
        "A command that fails prints one object on stderr and nothing on stdout. The exit
code is {EXIT_FAILED}, or {EXIT_USAGE} for a wrong command line. Nothing was written.

  {{\"format\":\"{}\",\"errors\":[{{\"code\":\"invalid_operation\",\"path\":\"ops[2].width\",\"message\":\"…\"}}]}}

  code         what kind of error: one of those below
  path         where: a field of the plan (ops from 0) or a flag
  message      what is wrong
  hint         what usually helps
  suggestions  for a name there is none of: near ones and how they are used
  span         the line and column in the plan's text
  matches      ambiguous: how many there are
  detail       what more is known

Faults that can be seen without the document come all together. Once it is
open, the first operation that does not apply is the only error.

codes:
",
        app.tool
    );
    for c in &ERROR_CODES {
        b += &format!("  {:<18} {}: {}.\n", c.code, c.when, c.then);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reference has every code there is, in the order of the constants.
    #[test]
    fn every_code() {
        let source = include_str!("errors.rs").lines();
        let codes = source.filter_map(|l| l.strip_prefix("pub const CODE_")?.split('"').nth(1));
        let listed: Vec<&str> = ERROR_CODES.iter().map(|c| c.code).collect();
        assert_eq!(listed, codes.collect::<Vec<_>>());
    }

    /// The whole document is named where the format's text.replace takes it.
    #[test]
    fn whole_document() {
        let takes = |op: &str, doc: &str| {
            takes_document(&[OpDoc {
                name: op.into(),
                fields: vec![FieldDoc {
                    name: "at".into(),
                    doc: doc.into(),
                    ..FieldDoc::default()
                }],
                ..OpDoc::default()
            }])
        };
        assert!(takes("text.replace", "A page (page0) or \"document\"."));
        assert!(!takes("text.replace", "A page of the document."));
        assert!(!takes("text.set", "A page or \"document\"."));
    }
}
