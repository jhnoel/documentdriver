use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;

/// SetSectionBoundary is section.set_boundary (docxdriver's set_section_boundary).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SetSectionBoundary {
    #[tag(
        json = "at",
        doc = "A body paragraph, by the id read shows, or $name: the section ends with it."
    )]
    pub at: ParagraphAddress,
    #[tag(
        json = "remove",
        default_ = "false",
        doc = "The paragraph stops ending a section, which joins the one after it."
    )]
    pub remove: bool,
    #[tag(
        json = "break_type",
        default_ = "null",
        enum_ = "next_page=nextPage,continuous,odd_page=oddPage,even_page=evenPage,next_column=nextColumn",
        schema = "w:ST_SectionMark",
        doc = "How the section after the boundary starts: on a new page, on the same page (continuous), and so on. Left out, as the section it was split from does. The section before the boundary starts as it did."
    )]
    pub break_type: Option<SectionBreak>,
}

impl Spec for SetSectionBoundary {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opSectionSetBoundary is section.set_boundary's entry in the operation table.
pub(crate) fn op_section_set_boundary() -> OpDef {
    OpDef {
        name: "section.set_boundary".into(),
        new: Some(Rc::new(|| Box::new(SetSectionBoundary::default()))),
        rules: set_section_boundary_rules(),
        track: Track::DirectOnly,
        direct: Direct::OnlyDirect,
        track_guards: REFUSED_IN_TRACK.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

impl SetSectionBoundary {
    /// Run makes a body paragraph end a section, or stops it ending one
    /// (sections.rs boundary). Word records no revision for a section break,
    /// so track mode refuses. Adding a boundary at paragraph X splits the
    /// section holding X: the new section, section:X, ends at X and starts as
    /// a copy of the properties of the section it was split from (its
    /// headers and footers included). The rest of that section, the one after
    /// the boundary, starts as break_type says (its w:type). Removing
    /// X's boundary merges its section into the one after it, which keeps
    /// its own properties and takes the removed section's header and footer
    /// references of the kinds it has none of, so its stories do not change;
    /// section:X then names nothing (not_found for later operations).
    /// Paragraphs with a pending property change, and sections with one, are
    /// refused: settle them first.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        if env.mode.0 == MODE_TRACK {
            return Err(reject(
                "refused_in_mode",
                "",
                "section.set_boundary cannot be tracked: Word records no revision for adding or removing a section break; use a direct plan",
            ));
        }
        let (part, x) = env.main()?;
        let (p, id) = env.body_paragraph(&self.at, "section.set_boundary")?;
        let Some(body) = x.body().filter(|b| p.parent() == Some(*b)) else {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "paragraph {id} is not a body-level paragraph: section boundaries are body paragraphs"
                ),
            ));
        };
        let ppr = docx_model::child_w(p, "pPr");
        if ppr.is_some_and(|n| docx_model::child_w(n, "pPrChange").is_some()) {
            return Err(reject_pending(
                "at",
                format!(
                    "paragraph {id} has a pending paragraph property change; settle it before editing a section boundary"
                ),
            ));
        }
        let existing = ppr.and_then(|n| docx_model::child_w(n, "sectPr"));
        let h = env.story(&part, body);
        if docx_model::child_w(body, "sectPr").is_none() {
            h.ensure_in(body, &docx_edit::w("sectPr"))?;
        }
        let nodes = docx_view::sect_pr_nodes(&x);
        let order: HashMap<Node, usize> = body
            .elements()
            .into_iter()
            .enumerate()
            .map(|(i, c)| (c, i))
            .collect();
        let position = |n: Option<Node>| n.and_then(|n| order.get(&n).copied()).unwrap_or(0);
        // The section holding p: the first boundary at or after it.
        let next = nodes.iter().position(|s| {
            let mut owner = s.parent();
            if docx_model::is_w(owner, "pPr") {
                owner = owner.and_then(|n| n.parent());
            }
            // A boundary inside a content control or table counts where the
            // body block that holds it stands.
            while let Some(n) = owner.filter(|&n| n != body && n.parent() != Some(body)) {
                owner = n.parent();
            }
            owner == Some(body) || position(owner) >= position(Some(p))
        });
        let Some(next) = next else {
            return Err(gostd::errors::new(
                "ops: the document has no final section properties",
            ));
        };
        let following = nodes[next];
        if docx_model::child_w(following, "sectPrChange").is_some() {
            return Err(reject_pending(
                "at",
                format!(
                    "the section holding {id} has a pending section property change; settle it first"
                ),
            ));
        }
        if self.remove {
            let Some(existing) = existing else {
                return Err(reject(
                    "not_found",
                    "at",
                    format!("paragraph {id} ends no section: there is no boundary to remove"),
                ));
            };
            let Some(&after) = nodes.get(next + 1) else {
                return Err(gostd::errors::new(
                    "ops: a paragraph's section boundary has no section after it",
                ));
            };
            if docx_model::child_w(after, "sectPrChange").is_some() {
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!(
                        "the section after {id} has a pending section property change; settle it before merging"
                    ),
                ));
            }
            carry_stories(&h, existing, after)?;
            h.remove_node(existing)?;
            env.drop_emptied(&h, ppr)?;
            return Ok(());
        }
        if existing.is_some() {
            return Err(reject(
                "operation_failed",
                "at",
                format!("paragraph {id} already ends a section (section:{id})"),
            ));
        }
        let clone = h.workspace().copy(following)?;
        h.workspace().record_copy(clone, following);
        let pp = h.ensure_in(p, &docx_edit::w("pPr"))?;
        h.place_new(pp, clone)?;
        if let Some(break_type) = &self.break_type {
            set_val(&h, following, "type", &break_type.0)?;
        }
        Ok(())
    }
}

/// carryStories gives section properties next a copy of each header and
/// footer reference of old whose kind next has none of, after next's own
/// references (sections.rs: the merged section keeps the stories it
/// showed).
pub(crate) fn carry_stories(
    h: &ooxml_edit::Handle,
    old: Node,
    next: Node,
) -> std::result::Result<(), gostd::Error> {
    let is_ref =
        |n: Node| docx_model::is_w(n, "headerReference") || docx_model::is_w(n, "footerReference");
    let has = |name: &str, kind: &str| {
        next.elements()
            .into_iter()
            .any(|c| docx_model::is_w(c, name) && ref_kind(c) == kind)
    };
    for c in old.elements() {
        if !is_ref(c) || has(c.local(), &ref_kind(c)) {
            continue;
        }
        let cp = h.workspace().copy(c)?;
        h.workspace().record_copy(cp, c);
        let at = next.elements().into_iter().find(|n| !is_ref(*n));
        h.place_at(next, cp, at)?;
    }
    Ok(())
}

/// refKind is a story reference's w:type, default when absent.
pub(crate) fn ref_kind(ref_: Node) -> String {
    docx_model::attr(ref_, "type").map_or_else(|| "default".to_string(), |v| v.into_owned())
}
