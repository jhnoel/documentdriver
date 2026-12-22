use crate::*;
use gostd::{strconv, strings};
use ooxml_tree::Node;

/// Stories a paragraph address may resolve into besides the main
/// document's body. An operation names the ones it takes; a paragraph of
/// another story is refused by name (operation_failed), never not_found.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Stories(pub u8);

impl std::ops::BitOr for Stories {
    type Output = Stories;

    /// The stories of either set.
    fn bitor(self, other: Stories) -> Stories {
        Stories(self.0 | other.0)
    }
}

/// storyChrome is a header or footer.
pub(crate) const STORY_CHROME: Stories = Stories(1);

/// storyNote is a footnote or endnote.
pub(crate) const STORY_NOTE: Stories = Stories(2);

/// storyComment is a comment.
pub(crate) const STORY_COMMENT: Stories = Stories(4);

/// anyStory is every story text and bookmark operations take.
pub(crate) const ANY_STORY: Stories = Stories(7);

/// storyOf names the kind of story paragraph p is in, from the root of
/// its part (a header, footer, footnote, endnote or comment), and
/// reports false for one of none of them.
pub(crate) fn story_of(p: Node) -> Option<(Stories, &'static str)> {
    let mut a = Some(p);
    while let Some(n) = a {
        for (local, kind, label) in [
            ("hdr", STORY_CHROME, "a header"),
            ("ftr", STORY_CHROME, "a footer"),
            ("footnote", STORY_NOTE, "a footnote"),
            ("endnote", STORY_NOTE, "an endnote"),
            ("comment", STORY_COMMENT, "a comment"),
        ] {
            if docx_model::is_w(n, local) {
                return Some((kind, label));
            }
        }
        a = n.parent();
    }
    None
}

impl Env {
    /// textParagraph resolves a paragraph address for a text or bookmark
    /// operation: a body paragraph, or a paragraph of any other story
    /// (storyParagraph with anyStory).
    pub(crate) fn text_paragraph(
        &self,
        at: &ParagraphAddress,
    ) -> std::result::Result<(String, Node, String), gostd::Error> {
        self.story_paragraph(at, ANY_STORY, "")
    }

    /// storyParagraph resolves a paragraph address: a body paragraph
    /// (env.paragraph), or else a paragraph of another story (headers,
    /// footers, footnotes, endnotes, comments) by its stored w14:paraId, as
    /// read shows it; "~n" picks the n-th of several sharing the id, and an
    /// alias resolves to the id it names (a paragraph an earlier operation
    /// inserted into a header has one). A paragraph of a story outside
    /// allow is refused with operation_failed naming the story and op; an
    /// address found nowhere keeps the body lookup's not_found.
    pub(crate) fn story_paragraph(
        &self,
        at: &ParagraphAddress,
        allow: Stories,
        op: &str,
    ) -> std::result::Result<(String, Node, String), gostd::Error> {
        let document = self.work().document_part();
        let err = match self.paragraph(at) {
            Ok((p, id)) => return Ok((document.to_string(), p, id)),
            Err(err) => err,
        };
        if rejection(&err).is_none_or(|r| r.msg.contains("joined")) {
            return Err(err);
        }
        let mut want = strings::to_upper(&at.0);
        if at.is_alias() {
            let name = at.0.strip_prefix('$').unwrap_or(&at.0);
            match self.work().registry().alias(name) {
                Ok(v) => want = strings::to_upper(&v),
                _ => return Err(err),
            }
        }
        let (mut base, mut nth) = (want.as_str(), 1);
        if let Some((b, n)) = want.split_once('~') {
            match strconv::atoi(n) {
                Ok(k) if k >= 2 => (base, nth) = (b, k),
                _ => return Err(err),
            }
        }
        let Ok(parts) = self.work().story_parts() else {
            return Err(err);
        };
        let mut seen = 0;
        for name in parts {
            if name == document {
                continue;
            }
            let Some(root) = self.work().tree(&name).ok().and_then(|doc| doc.root()) else {
                continue;
            };
            let mut found = None;
            root.walk(&mut |n| {
                if found.is_some() {
                    return false;
                }
                if docx_model::is_w(n, "p")
                    && docx_model::attr(n, "paraId").is_some_and(|v| strings::to_upper(&v) == base)
                {
                    seen += 1;
                    if seen == nth {
                        found = Some(n);
                    }
                }
                found.is_none()
            });
            let Some(found) = found else {
                continue;
            };
            if let Some((kind, label)) = story_of(found)
                && allow.0 & kind.0 == 0
            {
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!(
                        "paragraph {want} is in {label}; {op} takes paragraphs of the body{}",
                        story_list(allow)
                    ),
                ));
            }
            hidden_paragraph(found, &want)?;
            return Ok((name, found, want));
        }
        Err(err)
    }
}

/// storyList names the stories in allow, as the tail of a refusal
/// (", headers and footers").
pub(crate) fn story_list(allow: Stories) -> String {
    let mut names = Vec::new();
    if allow.0 & STORY_CHROME.0 != 0 {
        names.extend(["headers", "footers"]);
    }
    if allow.0 & STORY_NOTE.0 != 0 {
        names.extend(["footnotes", "endnotes"]);
    }
    if allow.0 & STORY_COMMENT.0 != 0 {
        names.push("comments");
    }
    match names.split_last() {
        None => " only".into(),
        Some((last, [])) => format!(" and {last}"),
        Some((last, rest)) => format!(", {} and {last}", rest.join(", ")),
    }
}
