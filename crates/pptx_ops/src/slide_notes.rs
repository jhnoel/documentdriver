use crate::*;
use gostd::errorf;
use pptx_derive::PML;
use pptx_ops_edit::slide_name;
use std::rc::Rc;

/// SlideSetSpeakerNotes is slide.set_speaker_notes: the slide's speaker notes, the text
/// of its notes slide's body placeholder (p:ph type="body"), are made to
/// show HTML, through text.set's writer. A slide without a notes slide
/// gets one made from the deck's notes master; "" (or any HTML that is
/// one empty paragraph) on such a slide writes nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideSetSpeakerNotes {
    pub slide: String,
    pub html: String,
}

/// notesSlideXML is a new notes slide: PowerPoint's own, derived from
/// ppt/notesSlides/notesSlide1.xml of the PowerPoint 16 deck
/// shapecrawler/ShapeCrawler.Tests/Assets/018.pptx in the corpus (sha256
/// 022b101c142addb9ddc747fab5dfae9d52bd123f507d2554b78778f4c1fa2221):
/// its prolog, root, group properties and its "Slide Image Placeholder
/// 1" (p:ph type="sldImg") and "Notes Placeholder 2" (p:ph type="body"
/// idx="1") shapes byte for byte, which are also the placeholder
/// references 688 of the corpus's 700 PowerPoint notes body placeholders
/// carry (whatever idx the notes master gives its own), less its slide
/// number placeholder, the end-of-paragraph language and colour of the
/// empty notes paragraph, and its p14:creationId extension (optional, as
/// the PowerPoint 16 deck libreoffice-core/sd/qa/unit/data/pptx/
/// tdf104788.pptx shows).
pub(crate) static NOTES_SLIDE_XML: &[u8] = include_bytes!("../fragments/notesSlide.xml");

impl Op for SlideSetSpeakerNotes {
    /// Name implements Op.
    fn name(&self) -> String {
        "slide.set_speaker_notes".into()
    }

    /// apply makes the slide's notes show the operation's HTML.
    fn apply(&mut self, t: &Rc<Tx>) -> gostd::Result<()> {
        let part = t.slide_at("at", &self.slide)?;
        let rels = t.pkg.rels(&part).map_err(|err| {
            slide_unreadable(
                "at",
                "the slide's relationships cannot be read, so its notes slide cannot be found",
                cli::explain(&err),
                err,
            )
        })?;
        let mut notes = t.notes_slide_of(&part, &rels)?;
        if notes.is_empty() {
            if pptx_ops_text::empty(&self.html).map_err(|err| errorf!(wrap err; "html: {err}"))? {
                return Ok(()); // no notes slide shows empty notes already
            }
            notes = t.add_notes_slide(&part, &rels)?;
        } else if let Err(err) = t.pkg.part(&notes)?.tree() {
            return Err(slide_unreadable(
                "at",
                "the slide's notes slide is not well formed",
                err.to_string(),
                err,
            ));
        }
        let (ref_, n) =
            t.ws.notes_body(&notes)
                .map_err(|err| refuse("at", "", format!("{notes}: {err}")))?;
        match n {
            0 => {
                return Err(refuse(
                    "at",
                    "",
                    format!(
                        "the notes slide {notes} has no body placeholder (p:ph type=\"body\") to hold the notes; the tool does not add one"
                    ),
                ));
            }
            1 => {}
            _ => {
                return Err(refuse(
                    "at",
                    "",
                    format!(
                        "the notes slide {notes} has {n} body placeholders (p:ph type=\"body\"), not one; the tool does not choose where the notes go"
                    ),
                ));
            }
        }
        let h = t.ws.target(&ref_)?;
        let name = slide_name(&part);
        let also = t.slide_spellings(&part);
        let also: Vec<&str> = also.iter().map(String::as_str).collect();
        pptx_ops_text::set_at(&*h, &self.html, Some(Rc::new(h.rels())), &name, &[], &also)
            .map_err(|err| {
                let err = placeholder_error(err);
                errorf!(wrap err; "{name} notes: {err}")
            })?;
        t.noted_slides.borrow_mut().push(name);
        Ok(())
    }
}

impl Tx {
    /// notesSlideOf returns the notes slide part of the slide ("" when it
    /// has none), refusing a slide with several notes slide relationships or
    /// one whose target is missing: a new notes slide beside it would leave
    /// two.
    pub(crate) fn notes_slide_of(&self, part: &str, rels: &opc::Rels) -> gostd::Result<String> {
        let mut found = Vec::new();
        for r in rels.all() {
            if r.external() || !ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_NOTES_SLIDE) {
                continue;
            }
            found.push(rels.target_part(&r).map_err(|err| {
                refuse(
                    "at",
                    "",
                    format!(
                        "the notes slide relationship {} of {} does not name a part: {err}",
                        r.id,
                        slide_name(part)
                    ),
                )
            })?);
        }
        match &found[..] {
            [] => Ok(String::new()),
            [notes] if self.pkg.has(notes) => Ok(notes.clone()),
            [notes] => Err(refuse(
                "at",
                "",
                format!("the notes slide {notes} of {} is missing", slide_name(part)),
            )),
            _ => Err(refuse(
                "at",
                "",
                format!(
                    "{} has {} notes slide relationships; the tool does not choose one",
                    slide_name(part),
                    found.len()
                ),
            )),
        }
    }

    /// addNotesSlide makes the slide a notes slide from notesSlideXML under
    /// the next free /ppt/notesSlides/notesSlideN.xml, related to the deck's
    /// notes master and back to the slide as PowerPoint relates them (rId1
    /// the notes master, rId2 the slide), and returns its name. It refuses a
    /// deck without a notes master (the tool does not invent one), with
    /// several, a notes master that cannot be read or has no body
    /// placeholder for the notes to take their place and look from, and a
    /// strict deck (the template is transitional).
    pub(crate) fn add_notes_slide(&self, slide: &str, rels: &opc::Rels) -> gostd::Result<String> {
        let pres = self.ws.presentation()?;
        let prels = self.pkg.rels(&pres).map_err(|err| {
            refuse("at", "", format!("the presentation's relationships cannot be read to find the notes master: {err}"))
        })?;
        let mut masters = prels.all();
        masters.retain(|r| {
            !r.external() && ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_NOTES_MASTER)
        });
        let mrel = match &masters[..] {
            [] => {
                return Err(refuse(
                    "at",
                    "a deck saved by PowerPoint after its notes were opened has one",
                    format!(
                        "{} has no notes slide and the deck has no notes master to make one from; the tool does not invent a notes master",
                        slide_name(slide)
                    ),
                ));
            }
            [mrel] => mrel,
            _ => {
                return Err(refuse(
                    "at",
                    "",
                    format!(
                        "the presentation has {} notes master relationships; the tool does not choose one",
                        masters.len()
                    ),
                ));
            }
        };
        if mrel.type_ != ooxml_ctypes::REL_NOTES_MASTER {
            return Err(refuse(
                "at",
                "",
                format!(
                    "the deck uses the relationship vocabulary of {}; a new notes slide is made only in a transitional deck",
                    mrel.type_
                ),
            ));
        }
        let Some(master) = prels.target_part(mrel).ok().filter(|m| self.pkg.has(m)) else {
            return Err(refuse(
                "at",
                "",
                format!(
                    "the notes master relationship {} does not name a part of the deck",
                    mrel.id
                ),
            ));
        };
        self.notes_master_body(&master)?;
        let template = "/ppt/notesSlides/notesSlide.xml";
        let name = self
            .new_names(&[template.into()])?
            .remove(&opc::part_key(template))
            .unwrap_or_default();
        self.ws.declare_part(opc::CONTENT_TYPES_NAME);
        self.pkg.add_part(
            &name,
            NOTES_SLIDE_XML,
            ooxml_ctypes::CT_PRESENTATIONML_NOTES_SLIDE,
        )?;
        self.ws.declare_part(&name);
        let nrels = self.pkg.rels(&name)?;
        self.ws.declare_part(&nrels.name());
        nrels.add(&mrel.type_, &rel_target(&name, &master), false)?;
        nrels.add(ooxml_ctypes::REL_SLIDE, &rel_target(&name, slide), false)?;
        self.ws.declare_part(&rels.name());
        rels.add(
            ooxml_ctypes::REL_NOTES_SLIDE,
            &rel_target(slide, &name),
            false,
        )?;
        Ok(name)
    }

    /// notesMasterBody refuses a notes master that cannot be read or has no
    /// body placeholder: the new notes slide's body placeholder has no
    /// position or text style of its own and takes both from the master's.
    pub(crate) fn notes_master_body(&self, master: &str) -> gostd::Result<()> {
        let doc = self.pkg.part(master)?.tree().map_err(|err| {
            refuse(
                "at",
                "",
                format!(
                    "the notes master {master} cannot be read to make a notes slide from: {err}"
                ),
            )
        })?;
        let sp_tree = pptx_derive::path(doc.root(), PML, &["cSld", "spTree"]);
        if pptx_derive::placeholders_of(sp_tree, "body").is_empty() {
            return Err(refuse(
                "at",
                "",
                format!(
                    "the notes master {master} has no body placeholder for a new notes slide's text to take its place from"
                ),
            ));
        }
        Ok(())
    }

    /// NotedSlides returns the addresses of the slides slide.set_speaker_notes
    /// wrote, in order (a slide may repeat).
    pub fn noted_slides(&self) -> Vec<String> {
        self.noted_slides.borrow().clone()
    }
}
