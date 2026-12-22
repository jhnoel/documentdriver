// Inline content. An operation that adds one paragraph's content
// (paragraph.insert, and each item of its list form) takes the safe inline
// set only: text with run formatting, links, breaks, tabs, equations and
// footnotes and endnotes (whose reference the builder places through
// Options.Note). Paragraph and table structure, revision tags (the
// engine authors revisions), pending-format tags, fields,
// images and comment milestones are refused, as docxdriver's parse_with
// refuses them.
use crate::*;
use docx_html::{Atom, AtomKind, Item, ItemKind, Opt};

/// InlineAtoms checks that items, a parsed fragment of exactly one
/// paragraph, hold the safe inline set only and returns their atoms.
/// Refusals wrap ErrContent.
pub fn inline_atoms(items: &[Item]) -> std::result::Result<Vec<Atom>, gostd::Error> {
    inline_atoms_(items, true)
}

/// ParagraphAtoms is InlineAtoms without docxdriver's one-link rule: the
/// content of a whole paragraph, as read shows it, may mix linked and
/// unlinked text and several links (the lowering builds each link's own
/// w:hyperlink). Refusals wrap ErrContent.
pub fn paragraph_atoms(items: &[Item]) -> std::result::Result<Vec<Atom>, gostd::Error> {
    inline_atoms_(items, false)
}

/// inlineAtoms returns the inline atoms of items, requiring exactly one paragraph.
pub(crate) fn inline_atoms_(
    items: &[Item],
    one_link: bool,
) -> std::result::Result<Vec<Atom>, gostd::Error> {
    if items
        .iter()
        .filter(|it| it.kind == ItemKind::ItemParaOpen)
        .count()
        != 1
    {
        return Err(content_err(
            "inline HTML only: the content of one paragraph, without block elements",
        ));
    }
    let mut atoms = Vec::new();
    let mut link = LinkState {
        off: !one_link,
        ..Default::default()
    };
    let unlinked = Opt::default();
    for it in items {
        match it.kind {
            ItemKind::ItemParaOpen | ItemKind::ItemParaClose => continue,
            ItemKind::ItemStruct => {
                return Err(content_err(format!(
                    "table structure <{}> is not inline content",
                    it.struct_
                )));
            }
            ItemKind::ItemAtom => {}
        }
        let a = &it.atom;
        if a.ins.ok || a.del.ok {
            return Err(content_err(
                "revision tags (<ins>, <del>) are not content: the engine records revisions",
            ));
        }
        if a.field.ok {
            return Err(content_err("fields cannot be written through html"));
        }
        match a.kind {
            AtomKind::AtomChar => {
                if a.fmt_pending.ok {
                    return Err(content_err(
                        "a pending-format tag is not content: format changes are separate operations",
                    ));
                }
                link.note(&a.link)?;
            }
            AtomKind::AtomBr | AtomKind::AtomTab | AtomKind::AtomOpaque => link.note(&a.link)?,
            AtomKind::AtomEquation | AtomKind::AtomNote => link.note(&unlinked)?,
            AtomKind::AtomImage => return Err(content_err("images are not inline content")),
            AtomKind::AtomMilestone => {
                return Err(content_err(
                    "comment markers are not content: comments are separate operations",
                ));
            }
        }
        atoms.push(a.clone());
    }
    Ok(atoms)
}

/// linkState is docxdriver's note_link: one paragraph's inline content is
/// either wholly inside one hyperlink or has none. (The lowering itself
/// builds mixed content; the rule is the inline operations'.)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LinkState {
    pub(crate) off: bool,
    pub(crate) seen: bool,
    pub(crate) href: Opt<String>,
}

impl LinkState {
    /// note records the first link, refusing differing or mixed links.
    pub(crate) fn note(&mut self, link: &Opt<String>) -> std::result::Result<(), gostd::Error> {
        if self.off {
            return Ok(());
        }
        if !self.seen {
            self.seen = true;
            self.href = link.clone();
            return Ok(());
        }
        if self.href.ok && link.ok && self.href.v != link.v {
            return Err(content_err(
                "one paragraph's content cannot link to different targets: split it into separate operations",
            ));
        }
        if self.href.ok != link.ok {
            return Err(content_err(
                "the content mixes linked and unlinked text: keep a link's content whole, or split it into separate operations",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One paragraph holding atoms.
    fn paragraph(atoms: Vec<Atom>) -> Vec<Item> {
        let mut items = vec![Item {
            kind: ItemKind::ItemParaOpen,
            para: Some(Default::default()),
            ..Default::default()
        }];
        items.extend(atoms.into_iter().map(|atom| Item {
            kind: ItemKind::ItemAtom,
            atom,
            ..Default::default()
        }));
        items.push(Item {
            kind: ItemKind::ItemParaClose,
            ..Default::default()
        });
        items
    }

    /// Text "a", linked to href unless that is "".
    fn text(href: &str) -> Atom {
        Atom {
            text: "a".into(),
            link: Opt {
                v: href.into(),
                ok: !href.is_empty(),
            },
            ..Default::default()
        }
    }

    #[test]
    fn one_link_rule() {
        for (atoms, ok) in [
            (vec![text(""), text("")], true),
            (vec![text("x"), text("x")], true),
            (vec![text("x"), text("y")], false),
            (vec![text("x"), text("")], false),
            (
                vec![
                    text("x"),
                    Atom {
                        kind: AtomKind::AtomEquation,
                        ..Default::default()
                    },
                ],
                false,
            ),
        ] {
            let items = paragraph(atoms);
            let got = inline_atoms(&items);
            assert_eq!(got.is_ok(), ok);
            assert!(got.err().is_none_or(|e| e.is(&err_content())));
            assert!(paragraph_atoms(&items).is_ok());
        }
    }

    #[test]
    fn exactly_one_paragraph() {
        let mut two = paragraph(vec![text("")]);
        two.extend(paragraph(vec![]));
        assert!(inline_atoms(&two).is_err());
        assert!(inline_atoms(&[]).is_err());
    }
}
