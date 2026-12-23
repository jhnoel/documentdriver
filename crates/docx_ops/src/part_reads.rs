use crate::*;
use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// partReads are the reads an operation that replaces paragraphs of one
/// part makes for every paragraph, each made once, when first asked for:
/// the styles (view.LoadStyles of the read model), the part's
/// relationship targets by id (linkHrefs) and those of its hyperlinks
/// (reusing_links). An operation that replaces
/// many paragraphs (header.set paired with its story, keepStory) shares
/// one, so it reads the styles part and the part's relationships once,
/// not once per paragraph. Neither changes while the operation compares
/// and replaces paragraphs: the relationships it adds are for new links,
/// which no old paragraph names.
#[derive(Clone)]
pub(crate) struct PartReads {
    pub(crate) env: Rc<Env>,
    pub(crate) part: String,
    pub(crate) loaded: OnceCell<Rc<docx_view::Styles>>,
    /// targets are the relationship targets, or the error reading them.
    pub(crate) targets: OnceCell<std::result::Result<Rc<BTreeMap<String, String>>, gostd::Error>>,
    /// links are the targets of the external hyperlink relationships by id.
    pub(crate) links: OnceCell<HashMap<String, String>>,
}

impl Env {
    /// partReads returns the reads of part, none made yet.
    pub(crate) fn part_reads(self: &Rc<Self>, part: &str) -> Rc<PartReads> {
        Rc::new(PartReads {
            env: self.clone(),
            part: part.into(),
            loaded: OnceCell::new(),
            targets: OnceCell::new(),
            links: OnceCell::new(),
        })
    }
}

impl PartReads {
    /// styles returns the document's styles, loaded on the first call.
    pub(crate) fn styles(&self) -> Rc<docx_view::Styles> {
        self.loaded
            .get_or_init(|| docx_view::load_styles(&self.env.read_model()))
            .clone()
    }

    /// hrefs returns the part's relationship targets by id (linkHrefs), read
    /// on the first call.
    pub(crate) fn hrefs(&self) -> std::result::Result<Rc<BTreeMap<String, String>>, gostd::Error> {
        self.targets
            .get_or_init(|| self.env.link_hrefs(&self.part).map(Rc::new))
            .clone()
    }

    /// links returns the targets of the part's external hyperlink
    /// relationships by id, read on the first call.
    pub(crate) fn links(&self) -> gostd::Result<&HashMap<String, String>> {
        if let Some(links) = self.links.get() {
            return Ok(links);
        }
        let rels = self.env.work().package().rels(&self.part)?;
        let hyperlink = |rel: &opc::Relationship| {
            ooxml_ctypes::is(&rel.type_, ooxml_ctypes::REL_HYPERLINK) && rel.external()
        };
        let links = rels
            .all()
            .into_iter()
            .filter(hyperlink)
            .map(|rel| (rel.id, rel.target))
            .collect();
        Ok(self.links.get_or_init(|| links))
    }
}
