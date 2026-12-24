//! The keys of the results docx's commands print, for their help pages. A
//! key in a list or object is written with its path (matches[].at).

/// Keys are the rows of a result: a key and what it holds.
pub(crate) type Keys = &'static [(&'static str, &'static str)];

/// READ are the keys of read without --kind.
#[rustfmt::skip]
pub(crate) const READ: Keys = &[
    ("base", "the file's hash, for a plan's base"),
    ("kind, view", "document, and the --view shown"),
    ("markup", "the document as HTML"),
    ("properties", "the document's properties the file stores (title, creator, ...), as document.set_properties takes them"),
    ("even_and_odd", "whether even pages have headers and footers of their own, as document.set_even_odd_headers takes it; missing when the file does not say"),
    ("tables[]", "id; grid_twips, the column widths in twips; properties; rows[]"),
    ("tables[].rows[]", "properties, cells[]; or same_as_row alone, the number of an earlier row of this table with the same layout"),
    ("tables[].rows[].cells[]", "grid_column, its first grid column from 1; grid_span, when over 1; vertical_merge, restart or continue; logical, false for a cell merged into the one above; properties"),
    ("properties (of a table, row or cell)", "the stored properties by their OOXML names in snake_case, with their attributes as stored (sz in eighths of a point), enumerated values in snake_case and colours as #RRGGBB: {\"tbl_borders\":{\"top\":{\"val\":\"single\",\"sz\":\"4\",\"color\":\"#FF0000\"}}}"),
    ("shared_cell_properties[]", "properties several cells have, once; such a cell has shared_properties, the index here from 0, in place of properties"),
    ("sections[]", "id; index, from 1; final; implicit, when the file stores no properties for it; boundary_after, the paragraph that ends it; paragraph_start, paragraph_end, its body paragraphs, from 0, the end not in it"),
    ("sections[].page_size", "w and h in points; orient"),
    ("sections[].margins", "top, right, bottom, left, header, footer, gutter, in points"),
    ("sections[].columns", "num; space, in points; sep; equal_width; definitions[]: width and spacing of each column, in points"),
    ("sections[]", "break_type (next_page, continuous, even_page, odd_page, next_column); first_page; page_numbering: fmt, start"),
    ("sections[].stories[]", "its headers and footers: scope (hdr, ftr), kind (default, first, even), part, and explicit, false for one inherited"),
    ("styles, default_style", "the styles the markup names and the default, by id, each its resolved CSS"),
    ("other_styles[]", "the ids of the others; --kind styles describes them"),
    ("equations[]", "id; at, its paragraph; display, true for a block; editable, whether equation.replace takes it"),
    ("comments[]", "the threads, as --kind comments lists them"),
    ("assets[]", "the images: url, as the markup's src; asset_url; mime; size; parts"),
    ("selections.paragraphs[]", "[at, text]: the paragraphs whose text may read differently in the markup (tracked changes, placeholders, notes), with the text select matches"),
    ("selection_space", "view, final: selections and anchors count the text with tracked changes accepted; offset_unit, unicode_scalar"),
    ("id_repairs_needed", "how many paragraphs have an id the file does not store yet; the first apply stores them"),
    ("truncated.after", "the last paragraph with an address, or the last entry of another --kind, when --limit cut the result"),
    ("notes[]", "at, reason: each thing left out or not read"),
];

/// READ_KINDS are the keys of read with each other --kind.
#[rustfmt::skip]
pub(crate) const READ_KINDS: Keys = &[
    ("sections[]", "as above"),
    ("tables[], shared_cell_properties[]", "as above; --limit counts tables"),
    ("comments[]", "id; status, open or resolved; root and replies[], each author, date, text and the stored para_id and durable_id, a reply also id"),
    ("comments[].anchor.ranges[]", "the text the thread is on: at, select and occurrence as a plan takes them; start and end, for reading only; marked_text, when the marked text holds deleted text"),
    ("revisions[]", "in document order (a change of a paragraph's mark or format before those of its text), the body's first, then headers and footers, then notes: id; kind, the element's name (ins, del, move_from, move_to, r_pr_change, p_pr_change, sect_pr_change, tbl_pr_change, tr_pr_change, tc_pr_change, cell_ins, cell_del, cell_merge, ...); author; date"),
    ("revisions[].at", "the address of what it changes: a paragraph's id, or a table, row, cell or section; missing for what has no address"),
    ("revisions[].target", "what of it changed: text, paragraph_mark (its end: a paragraph split or joined), paragraph (its format), numbering, row, cell, table or section"),
    ("revisions[].text", "the text inserted, deleted, moved or reformatted; empty for another target"),
    ("revisions[].part", "the part, when not the main one"),
    ("bookmarks[]", "id; name; hidden, for a name Word hides; ooxml_id; start and end, paragraph ids; text, at most 200 characters; part"),
    ("styles[]", "id; type; name; based_on; next; default, when it is; css, resolved, of a paragraph or character style"),
    ("assets[]", "url; mime; size; parts; data_url, the image's bytes"),
];

/// FIND are the keys of find.
#[rustfmt::skip]
pub(crate) const FIND: Keys = &[
    ("base", "the file's hash"),
    ("matches[].at", "the paragraph's address"),
    ("matches[].text", "its whole text"),
    ("matches[].index", "a body paragraph's place, from 1"),
    ("matches[].story", "of any other paragraph: text_box, header, footer, footnote or endnote"),
    ("matches[].not_replaceable", "why text.replace would refuse the match"),
    ("truncated.after", "the last at, when --limit cut the search"),
    ("notes[]", "at, reason: each thing not searched"),
];

/// DIFF are the keys of diff.
#[rustfmt::skip]
pub(crate) const DIFF: Keys = &[
    ("base, other", "the two files' hashes"),
    ("changed[]", "every thing with an address that is new or not as in the first, once, as read shows it: a paragraph's id and html; tables, sections, comments and bookmarks as in read; a style the first does not define, id style: and its id, with type, name, based_on, next, default and css; id document, with what changed of the properties; was, the old address of a renamed bookmark"),
    ("deleted[]", "the addresses only the first has; a row, column or table stands for what it held"),
    ("parts[]", "the parts that differ, and those only one file has"),
    ("unchanged", "how many paragraphs, tables, sections, comments, bookmarks and parts are the same"),
];

/// VALIDATE are the keys of validate.
#[rustfmt::skip]
pub(crate) const VALIDATE: Keys = &[
    ("base", "the file's hash"),
    ("valid", "true when there is no finding"),
    ("findings[].part", "the part; empty for the package as a whole"),
    ("findings[].message", "what is wrong"),
    ("findings[].count", "how often it occurs in the part"),
    ("findings[].at[]", "up to five places: element (empty for XML that does not parse) and offset, in bytes; none for a fault of a whole part or the package"),
    ("findings[].new", "with --against: true when the file has more of it than the original"),
];

/// XML are the keys of xml's list of parts.
#[rustfmt::skip]
pub(crate) const XML: Keys = &[
    ("base", "the file's hash"),
    ("parts[].name", "with its leading slash"),
    ("parts[].content_type", "empty when the package gives none"),
    ("parts[].size", "in bytes"),
];
