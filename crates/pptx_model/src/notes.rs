use crate::*;
use ooxml_tree::Node;
use pptx_derive::{PML, child, path};
use std::rc::Rc;

/// Notes is a slide's speaker notes as read shows them: the text of its
/// notes slide's body placeholder (p:ph type="body"), in the text grammar
/// text.set and slide.set_speaker_notes take.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Notes {
    /// Part is the notes slide part; "" when the slide has none, and then
    /// read shows no notes.
    pub part: String,
    /// HTML is the body placeholder's text, when Shown.
    pub html: String,
    pub shown: bool,
    /// Reason says why a notes slide's text is not shown (Part set, Shown
    /// false): the part cannot be read, or it has no body placeholder or
    /// several.
    pub reason: String,
}

impl Deck {
    /// Notes reads the speaker notes of the slide part. A defect of the notes
    /// slide is not an error: the notes are left out with a Reason. The error
    /// is for a slide whose own relationships cannot be read.
    pub fn notes(&self, slide: &str) -> gostd::Result<Notes> {
        let (mut n, body) = self.notes_body(slide)?;
        if let Some((body, ctx)) = body {
            n.html = pptx_ops_text::render_at(
                &pptx_ops_text::read_body_with(body, Some(&ctx)),
                &short_name(slide),
            );
        }
        Ok(n)
    }

    /// notesBody is Notes with the notes' text body and its context in place
    /// of HTML; the body is None when the notes are not shown or have none.
    pub(crate) fn notes_body(
        &self,
        slide: &str,
    ) -> gostd::Result<(Notes, Option<(Node, NotesCtx)>)> {
        let rels = self.pkg.rels(slide)?;
        let left = |part: String, reason: String| {
            let n = Notes {
                part,
                reason,
                ..Default::default()
            };
            Ok((n, None))
        };
        let unreadable = |err: &gostd::Error| format!("unreadable: {}", cli::explain(err));
        let mut targets = Vec::new();
        for r in rels.all() {
            if r.external() || !rel_type(&r.type_, ooxml_ctypes::REL_NOTES_SLIDE) {
                continue;
            }
            match rels.target_part(&r) {
                Ok(tp) => targets.push(tp),
                Err(err) => {
                    return left(
                        r.target,
                        format!("the notes slide relationship's target is not a part name: {err}"),
                    );
                }
            }
        }
        let several = targets.len();
        let Some(part) = targets.into_iter().next() else {
            return Ok((Notes::default(), None));
        };
        if several > 1 {
            return left(
                part,
                format!("the slide has {several} notes slide relationships"),
            );
        }
        if !self.pkg.has(&part) {
            let reason = format!("the notes slide {part} is missing");
            return left(part, reason);
        }
        let doc = match self.pkg.part(&part).and_then(|pt| pt.tree()) {
            Ok(doc) => doc,
            Err(err) => return left(part, unreadable(&err)),
        };
        let root = root_of(doc);
        let bodies = pptx_derive::placeholders_of(path(root, PML, &["cSld", "spTree"]), "body");
        let shape = match bodies[..] {
            [] => {
                return left(
                    part,
                    "the notes slide has no body placeholder (p:ph type=\"body\") to hold its text"
                        .to_string(),
                );
            }
            [one] => one,
            _ => {
                return left(
                    part,
                    format!(
                        "the notes slide has {} body placeholders (p:ph type=\"body\"), not one",
                        bodies.len()
                    ),
                );
            }
        };
        let ctx = match self.notes_ctx(&part, root) {
            Ok(ctx) => ctx,
            Err(err) => return left(part, unreadable(&err)),
        };
        let n = Notes {
            part,
            shown: true,
            ..Default::default()
        };
        Ok((n, child(shape, PML, "txBody").map(|body| (body, ctx))))
    }

    /// notesCtx is the text context of a notes slide: colours through its
    /// notes master's colour map and theme (left without a hex when neither
    /// can be read, as a slide without a theme shows them), hyperlinks
    /// through the notes slide's relationships.
    pub(crate) fn notes_ctx(&self, part: &str, root: Option<Node>) -> gostd::Result<NotesCtx> {
        let rels = self.pkg.rels(part)?;
        let mut master = None;
        let mut theme = None;
        if let Ok((name, Some(mst))) = self.related(part, ooxml_ctypes::REL_NOTES_MASTER) {
            master = Some(mst);
            if let Ok((_, th)) = self.related(&name, ooxml_ctypes::REL_THEME) {
                theme = th;
            }
        }
        let cc = pptx_derive::slide_color_ctx(root, None, root_of(master), root_of(theme));
        Ok(NotesCtx { cc, rels })
    }
}

/// notesCtx resolves a notes body's colours and hyperlinks (text.Ctx).
pub(crate) struct NotesCtx {
    pub(crate) cc: pptx_derive::ColorCtx,
    pub(crate) rels: Rc<opc::Rels>,
}

impl pptx_ops_text::Ctx for NotesCtx {
    /// Color returns the displayed hex of a colour element, or false when
    /// there is no colour element.
    fn color(&self, prop: &str, el: Option<Node>) -> Option<String> {
        let mut n = pptx_derive::Notes::default();
        let col = self.cc.show_color(prop, el, None, &mut n)?;
        Some(col.hex.strip_prefix('#').unwrap_or(&col.hex).to_string())
    }

    /// Link returns the target and external flag of a relationship of the
    /// notes slide.
    fn link(&self, rid: &str) -> Option<(String, bool)> {
        let rel = self.rels.get(rid)?;
        let external = rel.external();
        Some((rel.target, external))
    }
}
