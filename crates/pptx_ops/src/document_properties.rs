use crate::*;
use gostd::Result;
use std::rc::Rc;

/// DocumentSetPropertiesSpec is document.set_properties: the deck's core
/// properties (/docProps/core.xml), as read's properties show them. It
/// takes no at: a package has one set of core properties.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct DocumentSetPropertiesSpec {
    #[tag(
        json = "title",
        doc = "The title (dc:title in /docProps/core.xml), as read's properties show it; \"\" writes an empty one."
    )]
    pub title: Opt<String>,
    #[tag(json = "subject", doc = "The subject (dc:subject).")]
    pub subject: Opt<String>,
    #[tag(json = "creator", doc = "The author (dc:creator).")]
    pub creator: Opt<String>,
    #[tag(
        json = "keywords",
        doc = "The keywords (cp:keywords), one string as read shows it."
    )]
    pub keywords: Opt<String>,
    #[tag(
        json = "description",
        doc = "The description, PowerPoint's Comments (dc:description)."
    )]
    pub description: Opt<String>,
    #[tag(json = "category", doc = "The category (cp:category).")]
    pub category: Opt<String>,
    #[tag(
        json = "content_status",
        doc = "The content status (cp:contentStatus)."
    )]
    pub content_status: Opt<String>,
}

impl PlanOp for DocumentSetPropertiesSpec {
    fn op_name(&self) -> String {
        "document.set_properties".into()
    }
}

impl DocumentSetPropertiesSpec {
    /// values returns the properties the spec sets, by key (coreprops.Of):
    /// the fields the plan gives.
    pub(crate) fn values(&self) -> ooxml_coreprops::Values {
        fn ptr(o: &Opt<String>) -> Option<&str> {
            o.set.then_some(o.v.as_str())
        }
        ooxml_coreprops::of(
            ptr(&self.title),
            ptr(&self.subject),
            ptr(&self.creator),
            ptr(&self.keywords),
            ptr(&self.description),
            ptr(&self.category),
            ptr(&self.content_status),
        )
    }
}

/// DocumentSetProperties is document.set_properties: each value is set
/// in the core properties part (coreprops.Set), which is added, with its
/// content type Override and package relationship, when the deck has
/// none. A value the part already holds writes nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocumentSetProperties {
    pub values: ooxml_coreprops::Values,
}

impl Op for DocumentSetProperties {
    fn name(&self) -> String {
        "document.set_properties".into()
    }

    /// apply sets the values through the edit core. A new part is added
    /// inside the transaction as the other part writers of this package add
    /// theirs: the content types stream, the part and the package
    /// relationships are each declared. Refusals are coreprops.Set's
    /// *cli.Error (unreadable_target, operation_failed), at the field where
    /// one property is at fault; the edit result reports them at the
    /// operation.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let cw = t.ws.core();
        ooxml_coreprops::set(&t.pkg, &cw, &self.values, &mut |name, data, ct, rel| {
            t.ws.declare_part(opc::CONTENT_TYPES_NAME);
            t.pkg.add_part(name, data, ct)?;
            t.ws.declare_part(name);
            ooxml_coreprops::relate(&t.pkg, &cw, rel, name)
        })?;
        t.properties_set.set(true);
        Ok(())
    }
}

impl Tx {
    /// set_properties reports whether the plan set the deck's properties.
    pub fn set_properties(&self) -> bool {
        self.properties_set.get()
    }
}
