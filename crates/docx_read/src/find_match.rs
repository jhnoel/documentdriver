use docx_model::View;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

/// matcher is find's test of one paragraph: it searches the text read
/// shows under the paragraph's address in the view (shownText) and, for a
/// hit in text the view joined in from another paragraph, records a note
/// naming the paragraph plans address that text in (contract §8).
pub(crate) struct Matcher<'a> {
    pub(crate) shown: Rc<docx_view::Visibility>,
    pub(crate) view: View,
    pub(crate) ids: &'a dyn Fn() -> Rc<HashMap<Node, String>>,
    pub(crate) query: &'a str,
    pub(crate) ignore_case: bool,
    pub(crate) pkg: &'a docx_model::Package,
    /// Builds the parts of every paragraph, hit or not, for the tests that
    /// compare the two.
    pub(crate) all_parts: bool,
}

impl Matcher<'_> {
    /// The form of s the search compares.
    fn fold<'s>(&self, s: &'s str) -> Cow<'s, str> {
        if self.ignore_case {
            casefold::simple(s).into()
        } else {
            s.into()
        }
    }

    /// match returns the text read shows under paragraph p's address and
    /// whether it contains the query; a paragraph read does not show under
    /// its own address is never listed.
    pub(crate) fn match_(&self, p: Node) -> Option<String> {
        let r = self.shown.rendered(p)?;
        let (text, parts) = if self.all_parts {
            shown_text(&r, self.view)
        } else {
            (text_of(&r, self.view), None)
        };
        let needle = self.fold(self.query);
        if !self.fold(&text).contains(&*needle) {
            return None;
        }
        // Most paragraphs are no hit, and most hits have one part.
        let parts = if self.all_parts || r.parts.len() < 2 {
            parts
        } else {
            shown_text(&r, self.view).1
        };
        self.note_joined(p, &r, parts.as_deref(), &needle);
        Some(text)
    }

    /// noteJoined records, for a hit in paragraph p, a note naming each other
    /// paragraph whose text (one of parts, aligned with r.Parts) an occurrence
    /// of needle overlaps: plans address that text in that paragraph, not in
    /// p. parts is nil when the joined texts do not make up the shown text;
    /// then every other paragraph with text is named. An empty query matches
    /// no text, so it is never noted.
    pub(crate) fn note_joined(
        &self,
        p: Node,
        r: &docx_view::Rendering,
        parts: Option<&[String]>,
        needle: &str,
    ) {
        if r.parts.len() < 2 || needle.is_empty() {
            return;
        }
        let ids = (self.ids)();
        let Some(at) = ids.get(&p) else { return };
        let mut spans: Vec<(usize, usize)> = Vec::new();
        if let Some(parts) = parts {
            let joined = parts.concat();
            let hay = self.fold(&joined);
            let mut i = 0;
            while let Some(k) = hay[i..].find(needle) {
                spans.push((i + k, i + k + needle.len()));
                // An occurrence starts at a character: go on after it.
                i += k + hay[i + k..].chars().next().map_or(1, char::len_utf8);
            }
        }
        let mut start = 0;
        for (i, &q) in r.parts.iter().enumerate() {
            let mut end = start;
            let hit = match parts {
                Some(parts) => {
                    end = start + self.fold(&parts[i]).len();
                    spans.iter().any(|s| s.0 < end && s.1 > start)
                }
                None => !docx_model::paragraph_text(q, self.view).is_empty(),
            };
            start = end;
            if q == p || !hit {
                continue;
            }
            let Some(id) = ids.get(&q) else { continue };
            let mark = if self.view == View::Baseline {
                "insertion"
            } else {
                "deletion"
            };
            self.pkg.note(
                at,
                &format!("part of this text is in paragraph {id} in the document as plans address it (its paragraph mark is a tracked {mark})"),
            );
        }
    }
}

/// text_of is the text of shown_text alone.
fn text_of(r: &docx_view::Rendering, v: View) -> String {
    if r.joined {
        return r
            .parts
            .iter()
            .map(|&q| docx_model::paragraph_text(q, v))
            .collect();
    }
    r.node
        .map(|n| docx_model::paragraph_text(n, v))
        .unwrap_or_default()
}

/// shownText returns the text read shows for rendering r in view v
/// (model.ParagraphText): the text of the paragraph it renders (a settled
/// copy's in the final and original views), or, for a group an unsettled
/// render joins, the texts of its paragraphs one after the other. It also
/// returns the view texts of r.Parts when they make up that text, else
/// nil.
pub(crate) fn shown_text(r: &docx_view::Rendering, v: View) -> (String, Option<Vec<String>>) {
    let parts: Vec<String> = r
        .parts
        .iter()
        .map(|&q| docx_model::paragraph_text(q, v))
        .collect();
    let joined = parts.concat();
    if r.joined {
        return (joined, Some(parts));
    }
    let text = r
        .node
        .map(|n| docx_model::paragraph_text(n, v))
        .unwrap_or_default();
    if text != joined {
        return (text, None);
    }
    (text, Some(parts))
}
