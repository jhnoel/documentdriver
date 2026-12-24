use crate::*;
use std::rc::Rc;

/// JoinParagraph is paragraph.join.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct JoinParagraph {
    #[tag(
        json = "at",
        doc = "The first of the two paragraphs: its id as read shows it (0A1B2C3D), or $name. It is joined with the paragraph after it."
    )]
    pub at: ParagraphAddress,
}

impl Spec for JoinParagraph {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// op_paragraph_join is paragraph.join's entry in the operation table.
pub(crate) fn op_paragraph_join() -> OpDef {
    OpDef {
        name: "paragraph.join".into(),
        new: Some(Rc::new(|| Box::new(JoinParagraph::default()))),
        direct_guards: vec![DELETED_BREAK.into()],
        ..Default::default()
    }
}

/// DELETED_BREAK is what direct mode refuses to join over.
const DELETED_BREAK: &str = "a paragraph break that is a tracked deletion already";

impl JoinParagraph {
    /// run deletes the mark of the paragraph, whose text and the next
    /// paragraph's stay as they are. A mark the author inserted (a tracked
    /// split) goes at once; a mark that is deleted already stays so. Direct
    /// mode accepts exactly the deletion it authored, moving the identity by
    /// the rule every join follows.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (part, p, id) = env.story_paragraph(&self.at, STORY_CHROME, "paragraph.join")?;
        if docx_model::paragraph_mark_del(p).is_some() {
            if env.mode.0 == MODE_TRACK {
                return Ok(());
            }
            return Err(reject_pending(
                "at",
                format!("blocked in paragraph {id}: it ends in {DELETED_BREAK}"),
            ));
        }
        let refuse = |why: &str| {
            reject(
                "operation_failed",
                "at",
                format!("blocked in paragraph {id}: {why}"),
            )
        };
        if docx_revise::ends_section(p) {
            return Err(refuse(
                "it ends a section, and joining it with the next paragraph would remove the section break; section.set_boundary removes one",
            ));
        }
        let Some(next) = docx_model::paragraph_join_target(p) else {
            return Err(refuse(
                "no paragraph comes right after it: it is the last of its story or cell, or a table or another block follows",
            ));
        };
        let rev = env.reviser();
        let ws = env.work().clone();
        rev.set_join(Rc::new(move |h, survivor, absorbed, restored| {
            ws.join_paragraphs(h, survivor, absorbed, restored)
                .map(drop)
        }));
        let label = format!("paragraph.join at {id}");
        let h = env.work().core().range(&part, &label, p, next)?;
        rev.mark_paragraph(&h, p, "del").map(drop)
    }
}
