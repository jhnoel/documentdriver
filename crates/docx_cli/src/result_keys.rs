//! The keys of the results docx's commands print, for their help pages. A
//! key in a list or object is written with its path (matches[].at).

use cli::{BASE, NOTES, ResultForm, ResultKey, TRUNCATED, key, maybe};

/// Keys are the rows of a result: a key and what it holds.
pub(crate) type Keys = &'static [ResultKey];

/// The forms of read's result.
pub(crate) const READ_RESULTS: &[ResultForm] = &[
    ResultForm {
        of: "of the document",
        shared: &[BASE, NOTES],
        keys: READ,
    },
    ResultForm {
        of: "with another --kind, which has its own of these",
        shared: &[BASE, NOTES],
        keys: READ_KINDS,
    },
];

/// The form of find's result.
pub(crate) const FIND_RESULTS: &[ResultForm] = &[ResultForm {
    of: "",
    shared: &[BASE, NOTES, TRUNCATED],
    keys: FIND,
}];

/// The form of diff's result.
pub(crate) const DIFF_RESULTS: &[ResultForm] = &[ResultForm {
    of: "",
    shared: &[],
    keys: DIFF,
}];

/// The form of validate's result.
pub(crate) const VALIDATE_RESULTS: &[ResultForm] = &[ResultForm {
    of: "",
    shared: &[BASE],
    keys: VALIDATE,
}];

/// The form of xml's list of parts.
pub(crate) const XML_RESULTS: &[ResultForm] = &[ResultForm {
    of: "",
    shared: &[BASE],
    keys: XML,
}];

/// READ are the keys of read without --kind.
#[rustfmt::skip]
pub(crate) const READ: Keys = &[
    key("kind, view", "document, and the --view shown"),
    key("markup", "the document as HTML; with --ids, addresses in it"),
    key("properties", "the document's properties the file stores (title, creator, ...), as document.set_properties takes them"),
    maybe("even_and_odd", "whether even pages have headers and footers of their own, as document.set_even_odd_headers takes it; missing when the file does not say"),
    key("tables[]", "id; grid_twips, the column widths in twips; properties; rows[]"),
    maybe("tables[].rows[]", "properties, cells[]; or same_as_row alone, the number of an earlier row of this table with the same layout"),
    maybe("tables[].rows[].cells[]", "grid_column, its first grid column from 1; grid_span, when over 1; vertical_merge, restart or continue; logical, false for a cell merged into the one above; properties"),
    maybe("properties (of a table, row or cell)", "the stored properties by their OOXML names in snake_case, with their attributes as stored (sz in eighths of a point), enumerated values in snake_case and colours as #RRGGBB: {\"tbl_borders\":{\"top\":{\"val\":\"single\",\"sz\":\"4\",\"color\":\"#FF0000\"}}}"),
    maybe("shared_cell_properties[]", "properties several cells have, once; such a cell has shared_properties, the index here from 0, in place of properties"),
    key("sections[]", "id; index, from 1; final; implicit, when the file stores no properties for it; boundary_after, the paragraph that ends it; paragraph_start, paragraph_end, its body paragraphs, from 0, the end not in it"),
    maybe("sections[].page_size", "w and h in points; orient"),
    maybe("sections[].margins", "top, right, bottom, left, header, footer, gutter, in points"),
    maybe("sections[].columns", "num; space, in points; sep; equal_width; definitions[]: width and spacing of each column, in points"),
    key("sections[]", "break_type (next_page, continuous, even_page, odd_page, next_column); first_page; page_numbering: fmt, start"),
    maybe("sections[].stories[]", "its headers and footers: scope (hdr, ftr), kind (default, first, even), part, and explicit, false for one inherited"),
    maybe("default_style", "the id of the style of a paragraph the markup names none for; --kind styles describes the styles"),
    maybe("equations[]", "id; at, its paragraph; display, true for a block; editable, whether equation.replace takes it"),
    maybe("comments[]", "the threads, as --kind comments lists them"),
    maybe("assets[]", "the images: url, as the markup's src; asset_url; mime; size; parts"),
    maybe("selections.paragraphs[]", "[at, text]: the paragraphs whose text may read differently in the markup (tracked changes, placeholders, notes), with the text select matches"),
    maybe("selection_space", "view, final: selections and anchors count the text with tracked changes accepted; offset_unit, unicode_scalar"),
    key("id_repairs_needed", "how many paragraphs have an id the file does not store yet; the first apply stores them"),
    maybe("left_out[]", "layout, when the document has some and --layout was not given"),
    maybe("page", "offset, count and total: how many paragraphs come before those shown, how many are shown, and how many there are; missing when all are shown"),
    maybe("truncated.after", "the last paragraph shown with an address, when more come after it"),
];

/// READ_KINDS are the keys of read with each other --kind.
#[rustfmt::skip]
pub(crate) const READ_KINDS: Keys = &[
    key("kind", "the kind"),
    maybe("id_repairs_needed", "as above"),
    maybe("selection_space", "as above"),
    maybe("page", "as above, of the entries"),
    maybe("truncated.after", "the last entry shown, when more come after it"),
    maybe("sections[]", "as above"),
    maybe("tables[], shared_cell_properties[]", "as above; --limit counts tables"),
    maybe("comments[]", "id; status, open or resolved; root and replies[], each author, date, text and the stored para_id and durable_id, a reply also id"),
    maybe("comments[].anchor.ranges[]", "the text the thread is on: at, select and occurrence as a plan takes them; start and end, for reading only; marked_text, when the marked text holds deleted text"),
    maybe("revisions[]", "in document order (a change of a paragraph's mark or format before those of its text), the body's first, then headers and footers, then notes: id; kind, the element's name (ins, del, move_from, move_to, r_pr_change, p_pr_change, sect_pr_change, tbl_pr_change, tr_pr_change, tc_pr_change, cell_ins, cell_del, cell_merge, ...); author; date"),
    maybe("revisions[].at", "the address of what it changes: a paragraph's id, or a table, row, cell or section; missing for what has no address"),
    maybe("revisions[].target", "what of it changed: text, paragraph_mark (its end: a paragraph split or joined), paragraph (its format), numbering, row, cell, table or section"),
    maybe("revisions[].text", "the text inserted, deleted, moved or reformatted; empty for another target"),
    maybe("revisions[].part", "the part, when not the main one"),
    maybe("bookmarks[]", "id; name; hidden, for a name Word hides; ooxml_id; start and end, paragraph ids; text, at most 200 characters; part"),
    maybe("styles[]", "id; type; name; based_on; next; default, when it is; css, resolved, of a paragraph or character style"),
    maybe("assets[]", "url; mime; size; parts; data_url, the image's bytes"),
];

/// FIND are the keys of find.
#[rustfmt::skip]
pub(crate) const FIND: Keys = &[
    key("matches[].at", "the paragraph's address"),
    maybe("matches[].text", "its whole text"),
    maybe("matches[].index", "a body paragraph's place, from 1"),
    maybe("matches[].story", "of any other paragraph: text_box, header, footer, footnote or endnote"),
    maybe("matches[].not_replaceable", "why text.replace would refuse the match"),
];

/// DIFF are the keys of diff.
#[rustfmt::skip]
pub(crate) const DIFF: Keys = &[
    key("base, other", "the two files' hashes"),
    key("changed[]", "every thing with an address that is new or not as in the first, once, as read shows it: a paragraph's id and html; tables, sections, comments and bookmarks as in read; a style the first does not define, id style: and its id, with type, name, based_on, next, default and css; id document, with what changed of the properties; was, the old address of a renamed bookmark"),
    key("deleted[]", "the addresses only the first has; a row, column or table stands for what it held"),
    key("parts[]", "the parts that differ, and those only one file has"),
    key("unchanged", "how many paragraphs, tables, sections, comments, bookmarks and parts are the same"),
];

/// VALIDATE are the keys of validate.
#[rustfmt::skip]
pub(crate) const VALIDATE: Keys = &[
    key("valid", "true when there is no finding"),
    key("findings[].part", "the part; empty for the package as a whole"),
    maybe("findings[].message", "what is wrong"),
    maybe("findings[].count", "how often it occurs in the part"),
    maybe("findings[].at[]", "up to five places: element (empty for XML that does not parse) and offset, in bytes; none for a fault of a whole part or the package"),
    maybe("findings[].new", "with --against: true when the file has more of it than the original"),
];

/// XML are the keys of xml's list of parts.
#[rustfmt::skip]
pub(crate) const XML: Keys = &[
    key("parts[].name", "with its leading slash"),
    maybe("parts[].content_type", "empty when the package gives none"),
    maybe("parts[].size", "in bytes"),
];
