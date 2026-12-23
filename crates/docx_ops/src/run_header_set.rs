use crate::*;
use std::rc::Rc;

/// SetHeader is header.set (docxdriver's set_header).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SetHeader {
    #[tag(
        json = "at",
        doc = "The section: section:0A1B2C3D as read shows it, section:final (the last), section:2 (counting from 1) or section:$name."
    )]
    pub at: SectionAddress,
    #[tag(
        json = "kind",
        default_ = "null",
        doc = "default when left out; first is the first page's, even the even pages'."
    )]
    pub kind: Option<ChromeKind>,
    #[tag(
        json = "html",
        chars = "xml",
        doc = "The whole header, as read shows it: one or more paragraphs."
    )]
    pub html: String,
    #[tag(
        json = "delete",
        doc = "Addresses of the equations and placeholders of the header that `html` leaves out on purpose, each as read shows it.",
        default_ = "[]"
    )]
    pub delete: Vec<String>,
    #[tag(
        json = "redline",
        default_ = "null",
        doc = "How a tracked replacement is marked: diff compares the old and the new text word by word, a punctuation mark being a word of its own, and marks only what differs (from 4.50 to 4.75 it marks 50 and 75); exact marks the whole old text deleted and the whole new text inserted. Default: the plan's redline, diff without one. Refused in direct mode."
    )]
    pub redline: Option<Redline>,
}

impl Sectioned for SetHeader {}

impl Spec for SetHeader {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opHeaderSet is header.set's entry in the operation table.
pub(crate) fn op_header_set() -> OpDef {
    OpDef {
        name: "header.set".into(),
        new: Some(Rc::new(|| Box::new(SetHeader::default()))),
        rules: set_header_rules(),
        track: Track::KeepsAdditions,
        direct: Direct::OwnPath,
        track_guards: STORY_SET_GUARDS.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

impl SetHeader {
    /// Run sets the section's header of a kind to html's paragraphs (setStory).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.use_redline(self.redline.as_ref());
        env.set_story(
            &header_story(),
            Some(&self.at),
            self.kind.as_ref(),
            &self.html,
            &self.delete,
        )
    }
}
