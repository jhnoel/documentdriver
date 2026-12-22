use crate::*;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// partReads are the reads an operation that replaces paragraphs of one
/// part makes for every paragraph, each made once, when first asked for:
/// the styles (view.LoadStyles of the read model) and the part's
/// relationship targets by id (linkHrefs). An operation that replaces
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
}

impl Env {
    /// partReads returns the reads of part, none made yet.
    pub(crate) fn part_reads(self: &Rc<Self>, part: &str) -> Rc<PartReads> {
        Rc::new(PartReads { env: self.clone(), part: part.into(), loaded: OnceCell::new(), targets: OnceCell::new() })
    }
}

impl PartReads {
    /// styles returns the document's styles, loaded on the first call.
    pub(crate) fn styles(&self) -> Rc<docx_view::Styles> {
        self.loaded.get_or_init(|| docx_view::load_styles(&self.env.read_model())).clone()
    }

    /// hrefs returns the part's relationship targets by id (linkHrefs), read
    /// on the first call.
    pub(crate) fn hrefs(&self) -> std::result::Result<Rc<BTreeMap<String, String>>, gostd::Error> {
        self.targets.get_or_init(|| self.env.link_hrefs(&self.part).map(Rc::new)).clone()
    }
}
