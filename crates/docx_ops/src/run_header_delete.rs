use crate::*;
use std::rc::Rc;

/// ClearHeader is header.delete (docxdriver's clear_header).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ClearHeader {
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
}

impl Sectioned for ClearHeader {}

impl Spec for ClearHeader {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opHeaderDelete is header.delete's entry in the operation table.
pub(crate) fn op_header_delete() -> OpDef {
    OpDef {
        name: "header.delete".into(),
        new: Some(Rc::new(|| Box::new(ClearHeader::default()))),
        rules: section_rules::<ClearHeader>(r#"{"op":"header.delete","at":"section:0"}"#),
        track: Track::EmptiesStory,
        direct: Direct::OwnPath,
        track_guards: STORY_DELETE_GUARDS.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

impl ClearHeader {
    /// Run deletes the section's header of a kind (deleteStory).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.delete_story(&header_story(), Some(&self.at), self.kind.as_ref())
    }
}
