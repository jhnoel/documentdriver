use crate::*;
use gostd::path;

impl Workspace {
    /// AddPart adds a new part name holding empty, with content type ct and a
    /// relationship of type rel from the main document part (a numbering part,
    /// a header or footer, the comment parts), and returns the relationship's
    /// id (the one RelID gives). It declares what it changes: the part, the
    /// content types stream and the main document's relationships part. It
    /// refuses up front, before any change, when the content types stream
    /// cannot register a part (opc.ErrContentTypes) or the name is taken. A
    /// name for a part that may occur more than once comes from PartName.
    pub fn add_part(&self, rel: &str, ct: &str, name: &str, empty: &str) -> gostd::Result<String> {
        self.add_part_from(&self.doc, rel, ct, name, self.part_xml(empty).as_bytes())
    }

    /// AddPartFrom is AddPart with the part's bytes and the relationship from
    /// part source (a header's picture is related from the header).
    pub fn add_part_from(
        &self,
        source: &str,
        rel: &str,
        ct: &str,
        name: &str,
        data: &[u8],
    ) -> gostd::Result<String> {
        self.pkg.registers_types()?;
        let name = &if name.starts_with('/') {
            name.to_string()
        } else {
            format!("/{name}")
        };
        if self.pkg.has(name) {
            gostd::bail!("edit: {name} already exists");
        }
        let rels = self.pkg.rels(source)?;
        self.core.declare_part(name);
        self.core.declare_part(opc::CONTENT_TYPES_NAME);
        self.pkg.add_part(name, data, ct)?;
        self.note_made(name);
        self.core.declare_part(&rels.name());
        rels.add(&self.rel_type(rel), &rel_target(source, name), false)
    }

    /// RelateFrom adds a relationship of type rel from part source to the
    /// existing part name and returns its id, declaring source's
    /// relationships part.
    pub fn relate_from(&self, source: &str, rel: &str, name: &str) -> gostd::Result<String> {
        let rels = self.pkg.rels(source)?;
        self.core.declare_part(&rels.name());
        rels.add(&self.rel_type(rel), &rel_target(source, name), false)
    }
}

/// relTarget is the relationship target of part name from part source:
/// relative when name is in source's directory or below it, else the
/// absolute part name.
pub(crate) fn rel_target(source: &str, name: &str) -> String {
    let dir = path::dir(source);
    if dir == "/" {
        return name.strip_prefix('/').unwrap_or(name).into();
    }
    name.strip_prefix(&format!("{dir}/")).unwrap_or(name).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rel_target_is_relative_below_the_source() {
        for (source, name, want) in [
            ("/word/document.xml", "/word/header1.xml", "header1.xml"),
            ("/word/document.xml", "/word/sub/x.xml", "sub/x.xml"),
            ("/word/document.xml", "/other/x.xml", "/other/x.xml"),
            ("/document.xml", "/x.xml", "x.xml"),
        ] {
            assert_eq!(
                rel_target(source, name),
                want,
                "rel_target({source}, {name})"
            );
        }
    }
}
