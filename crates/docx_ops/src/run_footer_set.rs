use crate::*;
use std::rc::Rc;

/// SetFooter is footer.set (docxdriver's set_footer).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SetFooter {
    #[tag(json = "at")]
    pub at: SectionAddress,
    #[tag(json = "kind", default_ = "null")]
    pub kind: Option<ChromeKind>,
    #[tag(json = "html", chars = "xml")]
    pub html: String,
    #[tag(
        json = "delete",
        doc = "Addresses of the equations and placeholders of the footer that `html` leaves out on purpose, each as read shows it.",
        default_ = "[]"
    )]
    pub delete: Vec<String>,
}

impl Sectioned for SetFooter {}

impl Spec for SetFooter {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opFooterSet is footer.set's entry in the operation table.
pub(crate) fn op_footer_set() -> OpDef {
    OpDef {
        name: "footer.set".into(),
        new: Some(Rc::new(|| Box::new(SetFooter::default()))),
        rules: set_footer_rules(),
        track: Track::ComplexField,
        direct: Direct::OwnPath,
        track_guards: STORY_SET_GUARDS.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

impl SetFooter {
    /// Run sets the section's footer of a kind to html's paragraphs (setStory).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.set_story(
            &footer_story(),
            Some(&self.at),
            self.kind.as_ref(),
            &self.html,
            &self.delete,
        )
    }
}
