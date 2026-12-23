use crate::*;
use gostd::json::Value;
use std::rc::Rc;

/// A function called at a named point of a read, for a memory budget.
pub type Checkpoint = Rc<dyn Fn(&str)>;

/// Options are what the read side takes from outside the package.
#[derive(Clone, Default)]
pub struct Options {
    /// Equation converts an Office Math element (m:oMath or m:oMathPara) to
    /// LaTeX, the docx CLI's one equation format (math.OMMLToLaTeX):
    /// paragraph entries list their equations with it (equations[].latex,
    /// and equations[].loss for content the LaTeX leaves out), and the HTML
    /// projection renders each as <equation display="inline|block">LaTeX
    /// </equation> (with data-loss likewise). When it is nil, reading
    /// or finding in a document with equations fails with ErrNoEquation.
    pub equation: Option<docx_view::EquationFunc>,
    /// Checkpoint, when set, is called where reading holds the most (the
    /// parsed document; the result beside it), for the memory budget
    /// (laws.WithinMemory).
    pub checkpoint: Option<Checkpoint>,
}

impl Options {
    /// mark calls the checkpoint, if any.
    pub(crate) fn mark(&self, name: &str) {
        if let Some(f) = &self.checkpoint {
            f(name);
        }
    }
}

gostd::sentinel! {
    /// ErrNoEquation is returned when a document has equations and Options has
    /// no OMML to LaTeX converter.
    pub fn err_no_equation = "read: the document has equations and no OMML to LaTeX converter is configured"
}

/// Result is what a read or find command prints (docs/contract.md,
/// section 4): the hash of the file read, the result's own fields, and
/// the notes.
///
/// (Go: `Result`)
#[derive(Clone, Default)]
pub struct ReadResult {
    /// Base is "sha256:<hex>" of the input bytes.
    pub base: String,
    /// Value holds the result's fields.
    pub value: Object,
    /// Notes are the damaged parts the command read around: each
    /// disabled only its own facet (model.Note). Empty when the result
    /// is complete.
    pub notes: Vec<docx_model::Note>,
}

impl ReadResult {
    /// Object returns the result as its top-level object: base, the fields
    /// (without nulls: a fact that is not derived is left out) and notes.
    pub fn object(&self) -> Object {
        let mut out = self.clone().fields();
        out.insert("base".into(), self.base.as_str().into());
        out
    }

    /// fields is object without base.
    fn fields(self) -> Object {
        let mut out = self.value;
        drop_null_members(&mut out);
        out.remove("base");
        let notes: Vec<Object> = self
            .notes
            .iter()
            .map(|n| object! { "at" => n.at.as_str(), "reason" => n.reason.as_str() })
            .collect();
        out.insert("notes".into(), notes.into());
        out
    }
}

/// drop_nulls removes every null member of an object of v, at any depth, in
/// place: a table inventory is large, and a second copy of it is the peak of
/// a diff. Lists keep their length: a null element stays.
fn drop_nulls(v: &mut Value) {
    match v {
        Value::Object(o) => drop_null_members(o),
        Value::Array(a) => a.iter_mut().for_each(drop_nulls),
        _ => {}
    }
}

/// drop_null_members removes the null members of o, and those of its values.
pub(crate) fn drop_null_members(o: &mut Object) {
    o.retain(|_, v| !matches!(v, Value::Null));
    o.values_mut().for_each(drop_nulls);
}

/// EncodeResult writes the result as JSON, base first and the other keys
/// sorted; compact, or indented when pretty.
pub fn encode_result(r: ReadResult, pretty: bool) -> gostd::Result<String> {
    let mut b = String::from("{");
    let base = object! { "base" => r.base.as_str() };
    encode_members(&mut b, &base, pretty, 0)?;
    b.push(',');
    encode_members(&mut b, &r.fields(), pretty, 0)?;
    if pretty {
        newline(&mut b, 0);
    }
    b.push('}');
    Ok(b)
}

/// SourceHash is "sha256:<hex>" of b: a document's base.
pub fn source_hash(b: &[u8]) -> String {
    cli::hash(b)
}

/// unreadable is the error for a read kind whose own part cannot be
/// read: the one read a damaged part fails (every other kind reads around
/// it and says so in notes).
pub(crate) fn unreadable(detail: &str) -> gostd::Error {
    cli::err!(
        cli::CODE_UNREADABLE_TARGET,
        "--kind",
        "the part this kind reads cannot be read"
    )
    .with_detail(detail)
    .into()
}

/// parse opens the document; a file that cannot be opened as a Word
/// document at all is an invalid_document error in opc's words
/// (cli.Wrap), as the other tools give it (rule R7).
pub(crate) fn parse(
    b: &(impl docx_model::Input + ?Sized),
) -> gostd::Result<Rc<docx_model::Document>> {
    docx_model::open_document(b).map_err(|err| cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err))
}

/// Kinds are the read kinds, in help order.
pub static KINDS: &[&str] = &[
    "document",
    "sections",
    "tables",
    "comments",
    "revisions",
    "bookmarks",
    "styles",
    "assets",
];

/// Read runs the read command: kind is the read kind ("document" when the
/// caller gave none) and viewName the --view value ("" for none), which
/// only the document kind (the HTML projection) uses. A file that cannot
/// be opened is an invalid_document error; a part that cannot be read is
/// a note, and the rest is read (docs/contract.md, section 10).
pub fn read(
    input: &(impl docx_model::Input + ?Sized),
    kind: &str,
    view_name: &str,
    opt: &Options,
) -> gostd::Result<ReadResult> {
    let st = parse(input)?;
    let base = st.source_string();
    opt.mark("read parsed");
    let value = match kind {
        "document" => read_document(&st, view_name, opt)?,
        "assets" => {
            object! { "kind" => "assets", "assets" => asset_manifest(&docx_model::assets(&st.pkg, true), false, true) }
        }
        "styles" => listing(
            list_styles(&st.pkg).map_err(|reject| unreadable(&reject))?,
            "styles",
        ),
        "comments" => {
            let threads = comment_threads(&st).map_err(|reject| unreadable(&reject))?;
            listing(object! { "comments" => threads }, "comments")
        }
        "sections" => listing(object! { "sections" => sections(&st, false) }, "sections"),
        "tables" => listing(tables(&st)?, "tables"),
        "revisions" => listing(list_revisions(&st, opt)?, "revisions"),
        "bookmarks" => listing(list_bookmarks(&st), "bookmarks"),
        _ => {
            let kind = gostd::fmt::q(kind);
            return Err(cli::err!(
                cli::CODE_USAGE,
                "--kind",
                "unknown read kind {kind}: {}",
                KINDS.join(", ")
            )
            .into());
        }
    };
    let res = ReadResult {
        base,
        value,
        notes: st.pkg.notes(),
    };
    opt.mark("read done");
    Ok(res)
}

/// listing adds the kind to a listing result.
pub(crate) fn listing(mut v: Object, kind: &str) -> Object {
    v.insert("kind".into(), kind.into());
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// base first, notes always present, no null members; a null list item stays.
    #[test]
    fn result_shape() {
        let r = ReadResult {
            base: "sha256:0".into(),
            value: object! { "a" => Value::Null, "l" => vec![Value::Null, object! { "x" => Value::Null }.into()] },
            notes: Vec::new(),
        };
        assert_eq!(
            encode_result(r.clone(), false).unwrap(),
            r#"{"base":"sha256:0","l":[null,{}],"notes":[]}"#
        );
        let r = ReadResult {
            base: "b".into(),
            ..Default::default()
        };
        assert_eq!(
            encode_result(r.clone(), true).unwrap(),
            "{\n  \"base\": \"b\",\n  \"notes\": []\n}"
        );
    }

    #[test]
    fn unknown_kind() {
        let b = testdoc::doc_only("<w:p/>");
        let err = read(&b, "x", "", &Options::default()).err().unwrap();
        assert!(
            err.to_string()
                .contains(r#"unknown read kind "x": document, sections, tables"#),
            "{err}"
        );
    }
}
