use crate::*;
use std::rc::Rc;

/// DocumentSetProperties is document.set_properties: the workbook's core
/// properties.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct DocumentSetProperties {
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
        doc = "The description, Excel's Comments (dc:description)."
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

impl Spec for DocumentSetProperties {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        DocumentSetProperties::run(self, env)
    }
}

/// opDocumentSetProperties is document.set_properties's entry in the
/// operation table.
pub(crate) fn op_document_set_properties() -> OpDef {
    let op = new_op::<DocumentSetProperties>(
        "document.set_properties",
        "Sets the workbook's core properties (/docProps/core.xml) as read's properties show them: each field given is set (\"\" writes an empty value), a field left out keeps its value, and a value the workbook already has writes nothing. last_modified_by, revision and created are never changed; modified becomes the time of the save, as with every plan that changes the document. A workbook with no core properties part gets one.",
    );
    let mut rules = vec![rule(
        "document.set_properties takes at least one property",
        "",
        |o: &DocumentSetProperties| o.values().is_empty(),
        r#"{"op":"document.set_properties"}"#,
    )];
    rules.extend(storable_rules());
    OpDef {
        rules,
        refuses: vec![
            no("a core properties part that cannot be read")
                .unreadable()
                .at(""),
        ],
        ..op
    }
}

/// storableRules are document.set_properties's rules that each property
/// holds only characters XML can store, one per field (its path).
pub(crate) fn storable_rules() -> Vec<Rule> {
    let writable = ooxml_coreprops::FIELDS.iter().filter(|f| f.writable);
    writable
        .map(|f| {
            let key = f.key.to_string();
            rule(
                &format!("{key} holds only characters XML can store (no control character other than tab, line feed or carriage return)"),
                &key.clone(),
                {
                    let key = key.clone();
                    move |o: &DocumentSetProperties| {
                        let Some(v) = o.values().remove(&key) else {
                            return false;
                        };
                        ooxml_coreprops::check(&ooxml_coreprops::Values::from([(key.clone(), v)])).is_some()
                    }
                },
                &format!(r#"{{"op":"document.set_properties","{key}":"\u0001"}}"#),
            )
        })
        .collect()
}

impl DocumentSetProperties {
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

    /// Run sets the core properties it names (coreprops.Set), adding the
    /// core properties part, registered and related from the package, when
    /// the workbook has none. A value the part already holds writes nothing;
    /// a part that cannot be read is the unreadable target. No value,
    /// formula or structure changes, so it asks for no recalculation.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (pkg, core) = (env.ws.package(), env.ws.core());
        let mut add_part = |name: &str, data: &[u8], ct: &str, rel: &str| {
            env.ws.add_part(name, data, ct)?;
            ooxml_coreprops::relate(&pkg, &core, rel, name)
        };
        match ooxml_coreprops::set(&pkg, &core, &self.values(), &mut add_part) {
            Ok(changed) => {
                if changed {
                    env.changed_document();
                }
                Ok(())
            }
            Err(e) => {
                let r = e.with_as(|ce: &cli::Error| Rejection {
                    detail: ce.detail.clone(),
                    ..refuse(&ce.code, &ce.path, ce.message.as_str())
                });
                Err(r.map_or(e, Rejection::into))
            }
        }
    }
}
