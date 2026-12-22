use crate::*;

impl CommentState {
    /// drop_drawing takes the sheet's VML drawing, emptied to xml, off its
    /// legacyDrawing element, which goes. The part goes with its
    /// relationship unless the sheet names it another way
    /// (legacyDrawingHF): by the same relationship, which then stays, or by
    /// one of its own.
    pub(crate) fn drop_drawing(
        &self,
        env: &Env,
        xml: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let named = self
            .s
            .attr_values_outside("legacyDrawing")
            .map_err(|err| unreadable_comments(&self.s, err.to_string()))?
            .contains_key(self.vmlrid.as_str());
        if named || self.s.rels_to(&self.vml_part).map_err(link_rels_err)? > 1 {
            if !named {
                self.s.remove_rel(&self.vmlrid)?;
            }
            env.ws.set_part_text(&self.vml_part, xml)?;
        } else {
            self.s.drop_rel_part(&self.vmlrid, &self.vml_part)?;
        }
        self.s.set_element("legacyDrawing", "")
    }
}
