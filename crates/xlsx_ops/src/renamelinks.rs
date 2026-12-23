use crate::*;
use gostd::Result;
use gostd::fmt::q;

/// DrawingLink is one internal hyperlink of a drawing: the drawing part
/// whose relationships hold it, the relationship id, and Location, the
/// relationship's target after "#" ("Budget!A1"). Shadowed marks a
/// relationship whose id an earlier relationship of the same part also
/// has, so that the id does not address it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DrawingLink {
    pub drawing: String,
    pub id: String,
    pub location: String,
    pub shadowed: bool,
}

/// RenameDrawingLinks returns the links whose location the rename of
/// sheet old to name changes, each with its new Location (RenameChecked:
/// quotes added or removed only as the new name requires). A location
/// that names old and does not lex cleanly refuses, as does a shadowed
/// link that names old (its id would rewrite another relationship): both
/// unreadable_target at at, the detail naming the link. A link that names
/// nothing the rename changes is left out.
pub fn rename_drawing_links(
    links: &[DrawingLink],
    old: &str,
    name: &str,
) -> Result<Vec<DrawingLink>> {
    let mut out = Vec::new();
    for l in links {
        let Some(location) = rename_checked(&l.location, old, name) else {
            return Err(rename_unreadable(format!(
                "a drawing hyperlink to {} does not lex cleanly and names sheet {}, so it cannot be renamed",
                q(&l.location),
                q(old)
            )));
        };
        if location == l.location {
            continue;
        }
        if l.shadowed {
            return Err(rename_unreadable(format!(
                "a drawing hyperlink to {} names sheet {}, and its relationship id {} is not unique in its part, so it cannot be renamed",
                q(&l.location),
                q(old),
                l.id
            )));
        }
        out.push(DrawingLink {
            location,
            ..l.clone()
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(id: &str, location: &str, shadowed: bool) -> DrawingLink {
        DrawingLink {
            drawing: "/xl/drawings/drawing1.xml".into(),
            id: id.into(),
            location: location.into(),
            shadowed,
        }
    }

    #[test]
    fn renames_only_what_names_the_sheet() {
        let links = [
            link("rId1", "Old!A1", false),
            link("rId2", "Other!A1", false),
            link("rId3", "'Old'!$B$2:$C$3", false),
            link("rId4", "Else!A1)", false),
            link("rId1", "Other!B1", true),
        ];
        let want = [
            link("rId1", "'New Name'!A1", false),
            link("rId3", "'New Name'!$B$2:$C$3", false),
        ];
        assert_eq!(
            rename_drawing_links(&links, "Old", "New Name").unwrap(),
            want
        );
        for bad in [link("rId5", "Old!A1)", false), link("rId1", "Old!A1", true)] {
            let err = rename_drawing_links(&[bad], "Old", "New").unwrap_err();
            let at = err
                .with_as(|r: &Rejection| (r.code.clone(), r.field.clone()))
                .unwrap();
            assert_eq!(
                at,
                (cli::CODE_UNREADABLE_TARGET.to_string(), "at".to_string())
            );
        }
    }
}
