use crate::*;
use std::rc::Rc;

impl Env {
    /// deleteStory is header.delete and footer.delete (headers.rs
    /// clear_chrome_typed): the section's explicit story of kind goes.
    /// Directly, its reference is removed (the section then inherits the
    /// previous section's story of that kind, as Word shows it). Word tracks
    /// a story's content, never its reference, so track mode deletes the
    /// story's content as tracked changes and leaves the story, empty once
    /// accepted (EmptiesStory); that is what removing it shows only in the
    /// first section, so a later section's is refused in track mode. A
    /// reference this plan made goes in either mode, as its making was not
    /// tracked either (the new part then goes at the end of the plan,
    /// edit.DropUnused), with the w:titlePg a first-page story's making
    /// implied, and the w:evenAndOddHeaders an even-page one's implied once
    /// no section has an even-page story.
    pub(crate) fn delete_story(
        self: &Rc<Self>,
        c: &Chrome,
        at: Option<&SectionAddress>,
        k: Option<&ChromeKind>,
    ) -> gostd::Result<()> {
        let kind = kind_of(k);
        let word = c.word;
        let (sect, n) = self.story_section(at)?;
        let Some(ref_) = story_ref(sect, c, kind) else {
            return Err(reject(
                "not_found",
                "at",
                format!("section {n} has no explicit {kind} {word} to delete"),
            ));
        };
        let made = !self.in_input(self.work().document_part(), ref_)?;
        if self.mode.0 == MODE_TRACK && !made {
            if n != 1 {
                return Err(reject(
                    "refused_in_mode",
                    "at",
                    format!(
                        "{word}.delete cannot be tracked in section {n}: removing a later section's {kind} {word} makes it inherit the previous section's, and Word cannot track a header or footer reference; use a direct plan"
                    ),
                ));
            }
            let Some(part) = self.story_part(ref_)? else {
                return Err(reject(
                    "unreadable_target",
                    "at",
                    format!(
                        "section {n}'s {kind} {word} reference does not resolve to a part of the package"
                    ),
                ));
            };
            let root = self.story_root(&part).map_err(|err| {
                unreadable(
                    "at",
                    format!("section {n}'s {kind} {word} cannot be read"),
                    fault_text(&err),
                )
            })?;
            if let Some(ch) = root.elements_seq().find(|ch| !is_paragraph_or_marker(*ch)) {
                return Err(reject(
                    "refused_in_mode",
                    "at",
                    format!(
                        "{word}.delete cannot be tracked here: the story holds a {}, and only paragraphs are tracked in a header or footer; use a direct plan",
                        ch.local()
                    ),
                ));
            }
            if self.shared_story(ref_, &part)? && !self.story_deleted(root) {
                return self.on_own_story(c, sect, ref_, &part, || self.delete_story(c, at, k));
            }
            let h = self.story(&part, root);
            return self.track_story(&h, &root.elements(), &[], None);
        }
        let h = self.section_handle(sect)?;
        self.work().release_story(&docx_model::attr_or(ref_, "id"));
        h.remove_node(ref_)?;
        match kind {
            "first" => self.drop_title_page(&h, sect),
            "even" => self.drop_even_and_odd(),
            _ => Ok(()),
        }
    }
}
