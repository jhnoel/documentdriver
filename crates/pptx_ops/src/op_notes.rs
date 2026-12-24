//! What each operation takes beyond its fields' texts, and what it refuses,
//! as `help <op>` lists them.

/// Notes are the lines of one operation's help.
#[derive(Clone, Copy, Debug, Default)]
pub struct Notes {
    /// What holds whatever the deck is; a plan that breaks one is refused
    /// before the deck is opened.
    pub rules: &'static [&'static str],
    /// What the operation refuses in a deck, with the code, and what it
    /// leaves as it is.
    pub refuses: &'static [&'static str],
}

/// op_notes returns the lines of the operation, none for one that has none.
pub fn op_notes(op: &str) -> Notes {
    let (rules, refuses): (&[&str], &[&str]) = match op {
        "object.add" => (
            &[
                "text (descr, title, name) holds no control character other than tab, line feed and carriage return",
                "a length is at most 2147483647 EMU (about 169093 points); with units emu lengths are whole numbers",
                "insets, crop and fill_rect give at least one side; a side of crop or fill_rect may be negative, which leaves room beside the image or draws it past the picture's sides; left and right together, and top and bottom, are less than 100",
                "a value in html outside its range is refused: all the text is new",
            ],
            &[
                "not_found (from_glue, to_glue): an object the slide lacks, or a site the object lacks; the hint lists its sites",
                "invalid_operation (from_glue, to_glue): a glued end without a point on an object whose sites are not known, such as a placeholder without a geometry; give the end's point",
                "invalid_operation (image): a path that names both a part of the deck and a file",
                "image and svg are paths, absolute or from the working directory (not from the plan file), of files up to 256 MiB, read when the operation runs",
                "a hazard, not refused: text_overflow, insets that leave no room for text",
            ],
        ),
        "object.set" => (
            &[
                "text (descr, title, name) holds no control character other than tab, line feed and carriage return",
                "insets, crop and fill_rect give at least one side; of crop and fill_rect left and right together, and top and bottom, are less than 100",
                "first and elbows are an elbow connector's, tx_box a shape's, image, svg, crop, fit, fill_rect and locks a picture's",
            ],
            &[
                "invalid_operation (the field): a value outside what the file format allows there, unless the object holds it already; sent back unchanged it is taken and writes nothing",
                "operation_failed (box): a connector's box beside from or to, unless it is the one read shows",
                "not_found (from_glue, to_glue): an object the slide lacks, or a site the object lacks; the hint lists its sites",
                "operation_failed (at): a chart, SmartArt or other object of kind other but a table, which is read only",
                "operation_failed (the field): any field but box on a table; its cells take text.set. Its columns and rows are sized in proportion with the box",
                "unreadable_target (at): a table whose cols, rows, cells or frame size read leaves out",
                "invalid_operation (image): a path that names both a part of the deck and a file",
            ],
        ),
        "object.move" => (
            &[],
            &[
                "operation_failed (at): an object of kind other but a table (a chart, SmartArt), which is read only",
            ],
        ),
        "object.duplicate" | "object.reorder" => (
            &[],
            &[
                "operation_failed (at): an object of kind other but a table (a chart, SmartArt), which is read only",
            ],
        ),
        "object.delete" => (
            &[],
            &[
                "operation_failed (at): an object of kind other but a table (a chart, SmartArt), which is read only",
                "a hazard, not refused: dangling_glue, a connector glued to the deleted object",
            ],
        ),
        "object.group" => (
            &["at names each object once"],
            &[
                "operation_failed (at[n]): objects of different containers; an object named twice, by an alias and by its address; an object that takes its fill from its group",
            ],
        ),
        "object.ungroup" => (
            &[],
            &[
                "operation_failed (at): a group that a child takes its fill from; a child whose place cannot be stored outside the group (one turned inside a group stretched one way)",
            ],
        ),
        "object.fit" => (
            &[],
            &[
                "operation_failed (at): an object that is no group; a group with children whose boxes are not known",
            ],
        ),
        "text.set" => (
            &[],
            &[
                "not_found (at): a row or cell the table lacks, or a cell of an object that is no table",
                "unreadable_target (at): a table whose cells read leaves out",
                "invalid_operation (html): a value outside its range, unless the text holds it already",
                "a new equation or field cannot be written",
                "an equation or field inside a paragraph's own alternate content shows as nothing or as plain text; html that changes, moves or leaves out that paragraph is refused",
                "equations and fields are numbered apart, in a cell as slide3/s17/row:2/cell:1/equation:1, in speaker notes as slide3/equation:1",
            ],
        ),
        "text.replace" => (
            &[
                "with holds no control character other than tab, line feed and carriage return; a line break takes the formatting around it",
                "at \"document\", matches are counted through the whole deck in find's order, for occurrence and for all; what find cannot read is left as it is",
            ],
            &[
                "not_found (select): no match; not_found (occurrence): one past the last match; not_found (at): a cell the table lacks",
                "ambiguous (select): several matches with neither occurrence nor all",
                "operation_failed (select): a match that touches an equation (U+FFFC in the text), a field, or a paragraph or line break; find marks it not_replaceable",
                "a match in an object PowerPoint keeps a picture of is replaced, and the picture stays as it was (hazard stale_picture)",
            ],
        ),
        "table.add" => (
            &[
                "cells, or rows and columns for an empty table; rows and columns beside cells are those of cells",
                "a table has 1 to 100 rows and columns",
                "column_widths has a width for each column",
                "a value in html outside its range is refused: all the text is new",
            ],
            &[
                "the style is PowerPoint's default, Medium Style 2 - Accent 1, in the deck's theme colours; another style, borders and fills of cells are not supported",
            ],
        ),
        "row.insert" | "column.insert" => (
            &["count is from 1 to 1000"],
            &[
                "the table grows by what is inserted, as in PowerPoint; changed shows its new box, and a table that then crosses the slide's edge has the hazard off_page: narrow it with object.set box, which scales its columns and rows",
                "unreadable_target (at): a stored width or height, or a frame size, outside what the file format allows; detail names it",
                "operation_failed (at): the frame would grow past 2147483647 EMU",
                "beside a merged cell, not inside it, the merge stays as it is",
            ],
        ),
        "row.delete" | "column.delete" => (
            &["count is from 1 to 1000"],
            &[
                "not_found (at): at and count reach past the last row or column",
                "a merged cell all of whose rows or columns are deleted goes with them",
                "a frame smaller than what is deleted takes the size of what is left",
            ],
        ),
        "slide.add" => (
            &["to and position go together"],
            &[
                "ambiguous (layout): an address two layouts share; the hint gives their parts, which layout takes too",
                "slideN is one more than any slide part the deck uses or the plan deleted, so a deleted slide's address does not come back",
                "placeholders are named as the layout's, numbered by their id less one (Title 1); one for a picture, media, a table, a chart or SmartArt has no text; the layout's other shapes are not copied",
                "custom shows do not list the new slide",
            ],
        ),
        "slide.duplicate" => (
            &["to and position go together; to may be at"],
            &[
                "slideN is one more than any slide part the deck uses or the plan deleted",
                "the notes master and the comment authors are shared, not copied; controls and chart styles are copied",
                "hazards on the copy are new, and later changes to it are in its changed entry alone",
            ],
        ),
        "slide.delete" => (
            &[],
            &[
                "detail names the slide and the relationship that link to this one",
                "deleted lists the slide after the objects earlier operations deleted; what they changed or named on the slide is no longer in changed, hazards or aliases",
                "embedded objects of the slide are deleted with it",
                "the slide count and titles in docProps/app.xml and a slide show's range of slides stay as they are",
            ],
        ),
        "slide.reorder" => (
            &[],
            &["changed lists every slide whose index changed; custom shows keep their own order"],
        ),
        "slide.set_speaker_notes" => (
            &[],
            &[
                "operation_failed (at): several notes masters",
                "invalid_operation (html): a value outside its range, unless the notes hold it already",
                "an equation or field the notes hold must be sent back, for there is no delete",
                "the image, header, footer, date and number of the notes page are not touched; \"\" keeps the page",
            ],
        ),
        "document.set_properties" => (
            &["at least one field"],
            &["a property cannot be removed; \"\" writes an empty one"],
        ),
        _ => (&[], &[]),
    };
    Notes { rules, refuses }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every line belongs to an operation of the table, and none is empty
    /// or ends as a sentence, since help lists them as items.
    #[test]
    fn lines() {
        for d in crate::OPS.iter() {
            let n = op_notes(d.name);
            for line in n.rules.iter().chain(n.refuses) {
                assert!(
                    !line.is_empty() && !line.ends_with('.'),
                    "{}: {line}",
                    d.name
                );
            }
        }
        assert!(op_notes("no.such").rules.is_empty());
    }
}
