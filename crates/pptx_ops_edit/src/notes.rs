use crate::*;

impl Workspace {
    /// NotesBody returns the address of the body placeholder of a notes slide
    /// part (the one p:sp directly in its p:cSld/p:spTree whose p:ph type is
    /// body, as derive.PlaceholdersOf finds it for the read model), and how
    /// many such placeholders the part has; the address is zero unless there
    /// is exactly one. Target on the address declares the placeholder, so
    /// its text may change and nothing else in the part.
    pub fn notes_body(&self, part: &str) -> std::result::Result<(Ref, i64), gostd::Error> {
        let (_, st) = self.sp_tree(part)?;
        let bodies = pptx_derive::placeholders_of(st, "body");
        let [body] = bodies[..] else {
            return Ok((Ref::default(), bodies.len() as i64));
        };
        let raw = object_id(body);
        let mut ord = 0;
        walk_projected(st, &mut |e| {
            if object_id(e) == raw {
                ord += 1;
            }
            e != body
        });
        if raw.is_empty() {
            gostd::bail!("{part}: the body placeholder has no p:cNvPr id");
        }
        Ok((
            Ref {
                part: part.to_string(),
                id: raw,
                ord,
            },
            1,
        ))
    }
}
