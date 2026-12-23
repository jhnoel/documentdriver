use crate::*;
use docx_model::View;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

/// DEFAULT_LIMIT is find's default --limit, the one of every format.
pub use cli::DEFAULT_LIMIT;

/// FindRequest is what find searches for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindRequest {
    pub query: String,
    /// Compare by simple Unicode case folding (casefold::simple), the rule
    /// of every format's find.
    pub ignore_case: bool,
    /// The most matches listed; 0 is no limit.
    pub limit: i64,
}

/// find lists the paragraphs read shows whose current text (tracked changes
/// accepted, the text select matches) contains the query: the body's, those
/// of its text boxes, of the headers and footers, and of the notes. A match
/// is where it is (at) and the whole text there, a body paragraph's index
/// or another's story, and not_replaceable when text.replace refuses the
/// query there. The empty query matches every text that is not empty.
pub fn find(
    input: &(impl docx_model::Input + ?Sized),
    req: &FindRequest,
    opt: &Options,
) -> gostd::Result<ReadResult> {
    let st = parse(input)?;
    let base = st.source_string();
    opt.mark("find parsed");
    let shown = docx_view::for_document(&st, docx_view::View::Markup)?;
    // The notes of making the addresses come first, whether a match needs
    // the addresses or not.
    if st.has_unstable_ids() {
        st.para_ids();
    }
    docx_view::load_stories(&st.pkg);
    let mut s = Search {
        st: &st,
        query: fold(&req.query, req.ignore_case).into_owned(),
        ignore_case: req.ignore_case,
        limit: req.limit,
        ids: OnceCell::new(),
        matches: Vec::new(),
        truncated: None,
    };
    for p in st.xml.paragraphs() {
        if shown.rendered(p.node).is_some() && s.add(p.node, "index", p.index.into(), "") {
            break;
        }
    }
    if s.truncated.is_none() {
        for p in shown_story_paragraphs(&st, &st.xml, View::All) {
            if shown.rendered(p.node).is_some() && s.add(p.node, "story", p.story.into(), &p.part) {
                break;
            }
        }
    }
    let mut value = object! { "matches" => s.matches };
    if let Some(after) = s.truncated {
        value.insert("truncated".into(), object! { "after" => after }.into());
    }
    let res = ReadResult {
        base,
        value,
        notes: st.pkg.notes(),
    };
    opt.mark("find done");
    Ok(res)
}

/// Searched is one paragraph find looks in: its part and its address, None
/// where it has none and find lists no match in it.
pub struct Searched {
    pub part: Rc<str>,
    pub paragraph: Node,
    pub address: Option<String>,
}

/// searched are the paragraphs find looks in, in its order.
pub fn searched(st: &Rc<docx_model::Document>) -> Vec<Searched> {
    let mut ids = addresses(st);
    let shown = docx_view::new_visibility(docx_view::View::Markup);
    let main: Rc<str> = st.pkg.document_part_name().into();
    let body = st.xml.paragraphs().into_iter();
    body.map(|p| (main.clone(), p.node))
        .chain(
            shown_story_paragraphs(st, &st.xml, View::All)
                .into_iter()
                .map(|p| (p.part, p.node)),
        )
        .filter(|(_, p)| shown.shown(*p))
        .map(|(part, paragraph)| Searched {
            part,
            paragraph,
            address: ids.remove(&paragraph),
        })
        .collect()
}

/// fold is the form of s the search compares.
fn fold(s: &str, ignore_case: bool) -> Cow<'_, str> {
    if ignore_case {
        casefold::simple(s).into()
    } else {
        s.into()
    }
}

/// Search is one find: the document, the query as fold gives it, the
/// paragraphs' addresses, made when a match needs them, the matches so far,
/// and the address of the last one when the limit cut the search.
struct Search<'a> {
    st: &'a Rc<docx_model::Document>,
    query: String,
    ignore_case: bool,
    limit: i64,
    ids: OnceCell<HashMap<Node, String>>,
    matches: Vec<Object>,
    truncated: Option<String>,
}

impl Search<'_> {
    /// add lists paragraph p, with extra as its member key, when its current
    /// text contains the query, and reports whether the limit cut the search
    /// there. A paragraph without an address, which only one of a story other
    /// than the body can be, is left out with a note at its part.
    fn add(&mut self, p: Node, key: &str, extra: gostd::json::Value, part: &str) -> bool {
        let text = docx_model::paragraph_text(p, View::Current);
        let folded = fold(&text, self.ignore_case);
        if text.is_empty() || !folded.contains(&self.query) {
            return false;
        }
        let ids = self.ids.get_or_init(|| addresses(self.st));
        let Some(at) = ids.get(&p) else {
            self.st.pkg.note(part, "text that matches is in a paragraph without a w14:paraId: it has no address, so no operation can name it; in a header or footer, header.set and footer.set replace the whole");
            return false;
        };
        let n = self.matches.len();
        if self.limit > 0 && n as i64 >= self.limit {
            let last = self.matches[n - 1].get("at").and_then(|at| at.as_str());
            let after = last.unwrap_or_default().to_string();
            self.st.pkg.note(
                &after,
                &format!("search stopped after {n} matches at --limit"),
            );
            self.truncated = Some(after);
            return true;
        }
        let refused = docx_span::not_replaceable(p, &occurrences(&folded, &self.query));
        let mut m = object! { "at" => at.as_str(), "text" => text.as_str() };
        m.insert(key.into(), extra);
        if let Some(why) = refused {
            m.insert("not_replaceable".into(), why.into());
        }
        self.matches.push(m);
        false
    }
}

/// addresses returns the address of every paragraph of st that has one.
fn addresses(st: &Rc<docx_model::Document>) -> HashMap<Node, String> {
    let ids = st.para_ids();
    let body = ids.ids.iter().map(|(&p, id)| (p, id.id.clone()));
    let stories = docx_view::story_paragraphs(st);
    body.chain(stories.into_iter().map(|p| (p.node, p.id)))
        .collect()
}

/// occurrences returns the character ranges of the non-overlapping
/// occurrences of query in text, left to right, as select counts them; none
/// of the empty query.
fn occurrences(text: &str, query: &str) -> Vec<(i64, i64)> {
    if query.is_empty() {
        return Vec::new();
    }
    let n = query.chars().count() as i64;
    let (mut from, mut chars) = (0, 0);
    let mut out = Vec::new();
    for (at, _) in text.match_indices(query) {
        chars += text[from..at].chars().count() as i64;
        out.push((chars, chars + n));
        (from, chars) = (at + query.len(), chars + n);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NOTE is the note every document of these tests has.
    const NOTE: &str = r#"{"at":"[Content_Types].xml","reason":"the package has no content types stream [Content_Types].xml: no content type is read from it"}"#;

    /// found gives the matches of query in the document of body, as JSON.
    fn found(body: &str, query: &str, ignore_case: bool, limit: i64) -> String {
        let req = FindRequest {
            query: query.into(),
            ignore_case,
            limit,
        };
        let res = find(&testdoc::doc_only(body), &req, &Options::default()).unwrap();
        let out = encode_result(res, false).unwrap();
        let rest = &out[out.find(r#""matches""#).unwrap()..];
        // The fixture has no content types, which is noted.
        rest.replacen(NOTE, "", 1).replace("[,", "[")
    }

    /// para is a paragraph with an id of one digit and content.
    fn para(id: u8, content: &str) -> String {
        format!(r#"<w:p w14:paraId="0000000{id}">{content}</w:p>"#)
    }

    /// run is a run of text.
    fn run(text: &str) -> String {
        format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
    }

    /// The text is the one select matches: deleted text is not in it, and a
    /// paragraph a change joins to the next one is listed by itself.
    #[test]
    fn current_text() {
        let body = [
            para(1, &(run("ΟΔΟΣ one") + r#"<w:del w:id="1" w:author="A"><w:r><w:delText> gone</w:delText></w:r></w:del>"#)),
            para(2, r#"<w:pPr><w:rPr><w:del w:id="2" w:author="A"/></w:rPr></w:pPr><w:ins w:id="3" w:author="B"><w:r><w:t>added</w:t></w:r></w:ins>"#),
            para(3, ""),
        ]
        .concat();
        let one = r#"{"at":"00000001","index":1,"text":"ΟΔΟΣ one"}"#;
        let added = r#"{"at":"00000002","index":2,"text":"added"}"#;
        for (query, ignore_case, want) in [
            ("gone", false, String::new()),
            ("οδος", false, String::new()),
            ("οδος", true, one.into()),
            ("add", false, added.into()),
            ("", false, format!("{one},{added}")),
        ] {
            assert_eq!(
                found(&body, query, ignore_case, 0),
                format!(r#""matches":[{want}],"notes":[]}}"#),
                "{query}"
            );
        }
    }

    /// Exactly limit matches is not a cut; one more names the last kept.
    #[test]
    fn limit_cuts() {
        let body: String = (1..=3).map(|i| para(i, &run("tab"))).collect();
        assert!(!found(&body, "tab", false, 3).contains("truncated"));
        let cut = found(&body, "tab", false, 2);
        assert!(
            cut.contains(r#""truncated":{"after":"00000002"}"#) && !cut.contains("00000003"),
            "{cut}"
        );
        assert!(
            cut.contains(r#""notes":[{"at":"00000002","reason":"search stopped after 2 matches at --limit"}]"#),
            "{cut}"
        );
    }

    /// Each structure text.replace refuses gives its reason, in a match that
    /// touches it and in no other of the paragraph.
    #[test]
    fn reasons() {
        let ruby = format!(
            "<w:r><w:ruby><w:rt>{}</w:rt><w:rubyBase>{}</w:rubyBase></w:ruby></w:r>",
            run("up"),
            run("bc")
        );
        let field = format!(r#"<w:fldSimple w:instr="PAGE">{}</w:fldSimple>"#, run("bc"));
        let control = format!("<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>", run("bc"));
        let comment = r#"<w:commentRangeStart w:id="0"/>"#.to_string() + &run("bc");
        let turned = format!(r#"<w:bdo w:val="rtl">{}</w:bdo>"#, run("bc"));
        for (content, why) in [
            (&ruby, "ruby"),
            (&field, "field"),
            (&control, "content_control"),
            (&comment, "comment"),
            (&turned, "direction"),
            (&run("bc"), ""),
        ] {
            let body = para(1, &(run("xx a") + content + &run("d")));
            let text = found(&body, "", false, 0);
            let shown = text.split(r#""text":"xx "#).nth(1).unwrap();
            let shown = &shown[..shown.find('"').unwrap()];
            assert!(
                !found(&body, "xx", false, 0).contains("not_replaceable"),
                "{why}"
            );
            let hit = found(&body, shown, false, 0);
            let want = format!(r#""not_replaceable":"{why}""#);
            assert_eq!(hit.contains(&want), !why.is_empty(), "{why}: {hit}");
        }
    }
}
