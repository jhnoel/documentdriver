use crate::*;
use std::rc::Rc;

/// DocumentSetPropertiesSpec is document.set_properties: the drawing's
/// core properties.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct DocumentSetPropertiesSpec {
    #[tag(
        json = "title,omitempty",
        plan = "optional",
        doc = "The title (dc:title in /docProps/core.xml), as read's properties show it; \"\" writes an empty one."
    )]
    pub title: Option<String>,
    #[tag(
        json = "subject,omitempty",
        plan = "optional",
        doc = "The subject (dc:subject)."
    )]
    pub subject: Option<String>,
    #[tag(
        json = "creator,omitempty",
        plan = "optional",
        doc = "The author (dc:creator)."
    )]
    pub creator: Option<String>,
    #[tag(
        json = "keywords,omitempty",
        plan = "optional",
        doc = "The keywords (cp:keywords), one string as read shows it."
    )]
    pub keywords: Option<String>,
    #[tag(
        json = "description,omitempty",
        plan = "optional",
        doc = "The description, Visio's Comments (dc:description)."
    )]
    pub description: Option<String>,
    #[tag(
        json = "category,omitempty",
        plan = "optional",
        doc = "The category (cp:category)."
    )]
    pub category: Option<String>,
    #[tag(
        json = "content_status,omitempty",
        plan = "optional",
        doc = "The content status (cp:contentStatus)."
    )]
    pub content_status: Option<String>,
}

impl Runner for DocumentSetPropertiesSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        Self::run(self, ws, aliases, units, ids)
    }
}

/// setPropertiesRules are document.set_properties's document-independent
/// checks (coreprops.Check's messages): at least one property, and per
/// field a value XML can store.
pub(crate) fn set_properties_rules() -> Vec<String> {
    let mut out = vec!["document.set_properties takes at least one property".to_string()];
    for f in ooxml_coreprops::FIELDS {
        if f.writable {
            let bad = ooxml_coreprops::Values::from([(f.key.to_string(), "\x01".to_string())]);
            out.extend(ooxml_coreprops::check(&bad).map(|(msg, _)| msg));
        }
    }
    out
}

/// setPropertiesRefuses are document.set_properties's document-dependent
/// refusals, one per line.
pub(crate) static SET_PROPERTIES_REFUSES: &[&str] = &[
    "core properties that cannot be read (not well formed, a root other than cp:coreProperties, two package relationships to core properties, or one to a part the drawing lacks): unreadable_target",
    "a property stored twice or holding elements: unreadable_target at the field",
    "a drawing without core properties whose /docProps/core.xml exists unrelated: operation_failed",
];

impl DocumentSetPropertiesSpec {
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
}

/// checkSetProperties is document.set_properties's rule (coreprops.Check):
/// at least one property, each holding only characters XML can store.
pub(crate) fn check_set_properties(sp: &dyn Spec) -> Option<(String, String)> {
    ooxml_coreprops::check(&spec_as::<DocumentSetPropertiesSpec>(sp)?.values())
}

impl DocumentSetPropertiesSpec {
    /// DecodePlan implements cli.PlanDecoder for document.set_properties.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let fields = [
            may("title"),
            may("subject"),
            may("creator"),
            may("keywords"),
            may("description"),
            may("category"),
            may("content_status"),
        ];
        decode_members(v, path, d, &fields, &mut |name, v, path, d| {
            let mut s = String::new();
            d.value(v, path, &mut s);
            let dst = match name {
                "title" => &mut self.title,
                "subject" => &mut self.subject,
                "creator" => &mut self.creator,
                "keywords" => &mut self.keywords,
                "description" => &mut self.description,
                "category" => &mut self.category,
                _ => &mut self.content_status,
            };
            *dst = Some(s);
        });
    }

    /// Run applies document.set_properties (coreprops.Set): each field given
    /// is set, adding the core properties part, registered and related from
    /// the package, when the drawing has none. A value the part already holds
    /// writes nothing. Refusals are coreprops.Set's: invalid_operation at the
    /// field for a value XML cannot store or for no field at all,
    /// unreadable_target when the part cannot be read. It reports no changed
    /// page or shape.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        _arg1: &std::collections::BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        ooxml_coreprops::set(
            &ws.package(),
            &ws.core(),
            &self.values(),
            &mut |name, data, ct, rel| {
                ws.add_part(name, data, ct)?;
                ws.add_rel("/", rel, name.get(1..).unwrap_or(""))?;
                Ok(())
            },
        )?;
        Ok(Default::default())
    }
}
