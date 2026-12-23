use crate::*;
use std::rc::Rc;

/// SetProperties is document.set_properties, a contract-only operation
/// (docxdriver 0.5.2 has none): the document's core properties.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SetProperties {
    #[tag(
        json = "title",
        doc = "The title (dc:title in /docProps/core.xml), as read's properties show it; \"\" writes an empty one."
    )]
    pub title: Option<String>,
    #[tag(json = "subject", doc = "The subject (dc:subject).")]
    pub subject: Option<String>,
    #[tag(json = "creator", doc = "The author (dc:creator).")]
    pub creator: Option<String>,
    #[tag(
        json = "keywords",
        doc = "The keywords (cp:keywords), one string as read shows it."
    )]
    pub keywords: Option<String>,
    #[tag(
        json = "description",
        doc = "The description, Word's Comments (dc:description)."
    )]
    pub description: Option<String>,
    #[tag(json = "category", doc = "The category (cp:category).")]
    pub category: Option<String>,
    #[tag(
        json = "content_status",
        doc = "The content status (cp:contentStatus)."
    )]
    pub content_status: Option<String>,
}

impl Spec for SetProperties {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opDocumentSetProperties is document.set_properties's entry in the
/// operation table.
pub(crate) fn op_document_set_properties() -> OpDef {
    OpDef {
        name: "document.set_properties".into(),
        new: Some(Rc::new(|| Box::new(SetProperties::default()))),
        rules: vec![rule_x::<SetProperties>(
            "a property value XML can store; at least one property",
            |o| ooxml_coreprops::check(&o.values()),
            r#"{"op":"document.set_properties"}"#,
        )],
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

impl SetProperties {
    /// values returns the properties the operation sets, by key.
    pub(crate) fn values(&self) -> ooxml_coreprops::Values {
        ooxml_coreprops::of(
            self.title.as_deref(),
            self.subject.as_deref(),
            self.creator.as_deref(),
            self.keywords.as_deref(),
            self.description.as_deref(),
            self.category.as_deref(),
            self.content_status.as_deref(),
        )
    }

    /// Run sets the core properties it names (coreprops.Set), adding the core
    /// properties part, registered and related from the package, when the
    /// document has none. A value the part already holds writes nothing; a
    /// part that cannot be read is its unreadable target. Word records no
    /// revision for a document property, so it is applied directly in both
    /// change modes, as comments are. It never touches last_modified_by,
    /// revision or modified.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let ws = env.work();
        let set = ooxml_coreprops::set(
            ws.package(),
            ws.core(),
            &self.values(),
            &mut |name, data, ct, rel| {
                ws.add_part_from("/", rel, ct, name, data)?;
                Ok(())
            },
        );
        let Err(err) = set else { return Ok(()) };
        let refusal = err.with_as::<cli::Error, _>(|ce| Rejection {
            code: ce.code.clone(),
            field: ce.path.clone(),
            msg: ce.message.clone(),
            detail: ce.detail.clone(),
            ..Default::default()
        });
        Err(refusal.map_or(err, Into::into))
    }
}
