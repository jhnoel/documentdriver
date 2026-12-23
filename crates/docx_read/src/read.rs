use crate::*;
use docx_model::View;
use gostd::json::Value;
use ooxml_tree::Node;
use std::cell::OnceCell;
use std::collections::HashMap;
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

/// Find runs the find command: the paragraph entries whose text in view
/// contains query, the body's (paragraphEntries) then those of the
/// headers, footers and notes read shows (storyEntries). viewName is
/// "markup", "final" or "original". find searches the text read shows in
/// that view under the address read shows it under (matcher): a paragraph
/// read does not show with its own address is not listed (one in a
/// vertically merged continuation cell or a removed row, and, in the final
/// and original views, one a tracked change removes or joins into the
/// next), and text the view joins into a paragraph is found there, with a
/// note naming the paragraph plans address it in. With ignoreCase, query
/// and text are compared by simple Unicode case folding (casefold.Simple),
/// the rule of every tool's find; the text a match reports is the stored
/// text, never the folded one.
pub fn find(
    input: &(impl docx_model::Input + ?Sized),
    query: &str,
    ignore_case: bool,
    view_name: &str,
    opt: &Options,
) -> gostd::Result<ReadResult> {
    search(input, query, ignore_case, view_name, opt, false)
}

/// search is find, which makes the paragraphs' addresses and the parts of
/// their text only when a hit needs them. With all it makes them always, for
/// the tests that compare the two.
fn search(
    input: &(impl docx_model::Input + ?Sized),
    query: &str,
    ignore_case: bool,
    view_name: &str,
    opt: &Options,
    all: bool,
) -> gostd::Result<ReadResult> {
    let st = parse(input)?;
    let base = st.source_string();
    opt.mark("find parsed");
    let (v, rv) = match view_name {
        "final" => (View::Current, docx_view::View::Final),
        "original" => (View::Baseline, docx_view::View::Original),
        _ => (View::All, docx_view::View::Markup),
    };
    let shown = docx_view::for_document(&st, rv)?;
    // The notes of making the addresses come first, whether a hit needs the
    // addresses or not.
    if all || st.has_unstable_ids() {
        st.para_ids();
    }
    docx_view::load_stories(&st.pkg);
    let made: OnceCell<Rc<HashMap<Node, String>>> = OnceCell::new();
    let ids = || {
        let make = || {
            let mut ids: HashMap<Node, String> = st
                .para_ids()
                .ids
                .iter()
                .map(|(&p, id)| (p, id.id.clone()))
                .collect();
            ids.extend(
                docx_view::story_paragraphs(&st)
                    .into_iter()
                    .map(|p| (p.node, p.id)),
            );
            Rc::new(ids)
        };
        made.get_or_init(make).clone()
    };
    if all {
        ids();
    }
    let m = Matcher {
        shown: shown.clone(),
        view: v,
        ids: &ids,
        query,
        ignore_case,
        pkg: &st.pkg,
        all_parts: all,
    };
    let mut entries = paragraph_entries(&st, opt, &mut |p| m.match_(p))?;
    let main = shown.settled().unwrap_or_else(|| st.xml.clone());
    entries.extend(story_entries(&st, &main, &ids, v, opt, &mut |p| {
        m.match_(p)
    })?);
    let res = ReadResult {
        base,
        value: object! { "matches" => entries },
        notes: st.pkg.notes(),
    };
    opt.mark("find done");
    Ok(res)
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
    fn find_views_and_case() {
        let b = testdoc::doc_only(concat!(
            r#"<w:p w14:paraId="00000001"><w:r><w:t>ΟΔΟΣ one</w:t></w:r><w:del w:id="1"><w:r><w:delText> gone</w:delText></w:r></w:del></w:p>"#,
            r#"<w:p w14:paraId="00000002"><w:ins w:id="2"><w:r><w:t>added</w:t></w:r></w:ins></w:p>"#
        ));
        for (query, ignore, view, want) in [
            ("gone", false, "markup", 1),
            ("gone", false, "final", 0),
            ("gone", false, "original", 1),
            ("added", false, "original", 0),
            ("added", false, "final", 1),
            ("οδος", true, "markup", 1),
            ("οδος", false, "markup", 0),
            ("", false, "markup", 2),
        ] {
            let r = find(&b, query, ignore, view, &Options::default()).unwrap();
            assert_eq!(
                r.value["matches"].as_array().map(<[_]>::len),
                Some(want),
                "{query} {view}"
            );
        }
    }

    /// find must say the same whether it makes the addresses and the parts of
    /// the texts for a hit only or always: matches, notes and their order.
    #[test]
    fn find_makes_the_same_lazily() {
        const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
        let p = |attrs: &str, mark: &str, text: &str| {
            format!(
                r#"<w:p{attrs}><w:pPr><w:rPr>{mark}</w:rPr></w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
            )
        };
        let (del, ins) = (
            r#"<w:del w:id="90" w:author="A"/>"#,
            r#"<w:ins w:id="91" w:author="A"/>"#,
        );
        let ids =
            [r#" w14:paraId="0000000A""#, r#" w14:paraId="0000000A""#, ""].map(str::to_string);
        let body = |bad: &str| {
            [
                p(&ids[0], del, "one tw"),
                p(&ids[1], del, "o thr"),
                p(&ids[2], ins, "ee ΟΔΟΣ"),
                p(bad, "", "last tw"),
                format!("<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>", p("", "", "cell two")),
                r#"<w:p><w:r><w:t>note</w:t><w:footnoteReference w:id="2"/></w:r></w:p>"#.into(),
                format!(r#"<w:sectPr><w:headerReference xmlns:r="{REL}" w:type="default" r:id="rId1"/></w:sectPr>"#),
            ]
            .concat()
        };
        let part =
            |root: &str, inner: String| format!(r#"<w:{root} xmlns:w="{W}">{inner}</w:{root}>"#);
        let header = part("hdr", p("", del, "head tw") + &p("", "", "o"));
        let notes = part(
            "footnotes",
            format!(
                r#"<w:footnote w:id="2">{}</w:footnote>"#,
                p("", "", "foot two")
            ),
        );
        let rels = format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/header" Target="header1.xml"/><Relationship Id="rId2" Type="{REL}/footnotes" Target="footnotes.xml"/><Relationship Id="rId3" Type="{REL}/comments" Target="comments.xml"/></Relationships>"#
        );
        let (mut hits, mut noted) = (0, 0);
        for bad in ["", r#" w14:paraId="xyz""#] {
            // Only the addresses read the comments part.
            for (header, comments) in [(header.as_str(), "<w:comments"), ("<w:hdr", "<x/>")] {
                let b = testdoc::doc(
                    &body(bad),
                    &[
                        ("word/header1.xml", header),
                        ("word/footnotes.xml", &notes),
                        ("word/comments.xml", comments),
                        ("word/_rels/document.xml.rels", &rels),
                    ],
                );
                for query in ["", "two", "TWO", "three", "οδος", "tw", "o", "zzz"] {
                    for (view, ignore) in ["markup", "final", "original"]
                        .into_iter()
                        .flat_map(|v| [(v, false), (v, true)])
                    {
                        let [lazy, all] = [false, true].map(|all| {
                            search(&b, query, ignore, view, &Options::default(), all).unwrap()
                        });
                        assert_eq!(lazy.notes, all.notes, "{query} {view} {ignore}");
                        assert_eq!(
                            encode_result(lazy.clone(), false).unwrap(),
                            encode_result(all.clone(), false).unwrap(),
                            "{query} {view}"
                        );
                        hits += lazy.value["matches"].as_array().map_or(0, <[_]>::len);
                        noted += lazy
                            .notes
                            .iter()
                            .filter(|n| n.reason.starts_with("part of this text"))
                            .count();
                    }
                }
            }
        }
        assert!(hits > 200 && noted > 10, "{hits} hits, {noted} joined");
    }

    #[test]
    fn unknown_kind() {
        let b = testdoc::doc_only("<w:p/>");
        let err = read(&b, "x", "", &Options::default()).err().unwrap();
        assert!(
            err.to_string()
                .contains(r#"unknown read kind "x": document, comments"#),
            "{err}"
        );
    }
}
