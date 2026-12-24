//! The notes master PowerPoint gives a deck when its first notes are
//! written.
use crate::*;
use pptx_derive::{PML, child};
use pptx_ops_edit::slide_name;

/// The notes master of a new deck and the theme it names, as PowerPoint
/// writes them: ppt/notesMasters/notesMaster1.xml and ppt/theme/theme2.xml
/// of ShapeCrawler's ShapeCrawler.Tests/Assets/autoshapes/001.pptx (MIT;
/// written by Microsoft Office PowerPoint 16.0000, sha256 19cfe04f7ddd...),
/// byte for byte but for the master's p14:creationId extension, which is
/// optional.
const NOTES_MASTER_XML: &[u8] = include_bytes!("../notes_master/notesMaster.xml");

/// See NOTES_MASTER_XML.
const NOTES_THEME_XML: &[u8] = include_bytes!("../notes_master/theme.xml");

impl Tx {
    /// add_notes_master adds PowerPoint's notes master, with its theme, to
    /// the presentation pres, whose relationships prels name none. slide is
    /// the slide whose notes need it. It refuses a strict deck, as the
    /// template is transitional, and a presentation that lists a notes
    /// master all the same.
    pub(crate) fn add_notes_master(
        &self,
        slide: &str,
        pres: &str,
        prels: &opc::Rels,
    ) -> gostd::Result<()> {
        let strict = |r: &opc::Relationship| {
            ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_SLIDE_MASTER)
                && r.type_ != ooxml_ctypes::REL_SLIDE_MASTER
        };
        if let Some(r) = prels.all().iter().find(|r| strict(r)) {
            return Err(refuse(
                "at",
                "",
                format!(
                    "{} has no notes slide and the deck no notes master; the deck uses the relationship vocabulary of {}, and a notes master is added only to a transitional deck",
                    slide_name(slide),
                    r.type_
                ),
            ));
        }
        let h = self.ws.presentation_region()?;
        let root = h.elem(0);
        if child(root, PML, "notesMasterIdLst").is_some() {
            return Err(refuse(
                "at",
                "",
                "the presentation lists a notes master (p:notesMasterIdLst) it has no relationship to",
            ));
        }
        let templates = ["/ppt/notesMasters/notesMaster.xml", "/ppt/theme/theme.xml"];
        let names = self.new_names(&templates.map(String::from))?;
        let [master, theme] = templates.map(|t| names[&opc::part_key(t)].clone());
        self.ws.declare_part(opc::CONTENT_TYPES_NAME);
        for (name, data, type_) in [
            (
                &master,
                NOTES_MASTER_XML,
                ooxml_ctypes::CT_PRESENTATIONML_NOTES_MASTER,
            ),
            (&theme, NOTES_THEME_XML, ooxml_ctypes::CT_THEME),
        ] {
            self.pkg.add_part(name, data, type_)?;
            self.ws.declare_part(name);
        }
        let mrels = self.pkg.rels(&master)?;
        self.ws.declare_part(&mrels.name());
        mrels.add(ooxml_ctypes::REL_THEME, &rel_target(&master, &theme), false)?;
        self.ws.declare_part(&prels.name());
        let rid = prels.add(
            ooxml_ctypes::REL_NOTES_MASTER,
            &rel_target(pres, &master),
            false,
        )?;
        let list = h.ensure_in(root, &pptx_ops_edit::p("notesMasterIdLst"))?;
        let pfx = list.lookup_namespace(list.space()).unwrap_or_default();
        let (rel, decl) = rel_prefix(list);
        let rid = ooxml_xmlscan::escape_attr(&rid, b'"');
        let entry = format!(
            "<{}{decl} {rel}:id=\"{rid}\"/>",
            qname(pfx, "notesMasterId")
        );
        let cw = h.workspace();
        let entry = parse_one(cw, list, &entry)?;
        cw.insert(pres, ooxml_edit::into(list), entry, &[])
    }
}
