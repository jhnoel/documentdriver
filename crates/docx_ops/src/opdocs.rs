use std::sync::LazyLock;

/// opDocs holds each operation's description: docxdriver 0.5.2's doc
/// comments where the operation is its, in the contract's names.
pub(crate) static OP_DOCS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            (
                "bookmark.add",
                "Bookmark the paragraph `at`: its whole content, or the `select` span. Applied directly in both change modes (Word does not track bookmarks). A paragraph of a header, footer or note is taken too.",
            ),
            (
                "bookmark.delete",
                "Remove a bookmark; the text stays. Applied directly in both change modes (Word does not track bookmarks).",
            ),
            (
                "bookmark.move",
                "Move a bookmark to other text; its name and links to it stay. Applied directly in both change modes (Word does not track bookmarks).",
            ),
            (
                "bookmark.rename",
                "Rename a bookmark. Applied directly in both change modes (Word does not track bookmarks).",
            ),
            (
                "cell.format",
                "Change the cell's width, borders, fill, padding and alignment; what is left out stays. Tracked: a formatting change (w:tcPrChange).",
            ),
            (
                "cell.merge",
                "Merge a `row_span` × `column_span` block, counted in grid rows and columns, whose top left cell is `at` (the cell's position in its row, as read shows it). The merged cell holds the paragraphs of all the cells, empty ones too. Direct only.",
            ),
            ("cell.split", "Split the merged cell `at`. Direct only."),
            (
                "column.delete",
                "Delete `count` columns from the column `at`. Direct only.",
            ),
            (
                "column.insert",
                "Insert `count` columns before or after the column `at` (`table:1/column:2`). `cells` fills the new column from the top, for `count` 1, as `row.insert`'s fills a row. With `as`, new cell M of row N is `$<as>/row:N/cell:M`. Each new column is as wide as the column `at`, and the others keep their widths, so the table can become wider than the text: table.format `column_widths` sets them. Direct only.",
            ),
            (
                "comment.add",
                "Comment on the paragraph or the selected text; with to, on everything from there to a later paragraph or to_select in it. Applied directly in both change modes: Word does not track comments.",
            ),
            (
                "comment.delete",
                "Delete a comment and its replies. Applied directly in both change modes: Word does not track comments.",
            ),
            (
                "comment.reply",
                "Answer a comment, in its thread. Applied directly in both change modes: Word does not track comments.",
            ),
            (
                "comment.set_status",
                "Mark a comment thread open or resolved. Applied directly in both change modes: Word does not track comments.",
            ),
            (
                "document.set_even_odd_headers",
                "Give even pages headers and footers of their own, or not, in the whole document. Direct only.",
            ),
            (
                "document.set_properties",
                "Set the document's core properties (/docProps/core.xml): title, subject, creator, keywords, description, category, content_status, as read's `properties` show them. Each field given is set (\"\" writes an empty value); a field left out keeps its value; a value the document already has writes nothing. last_modified_by, revision and created are never changed; modified becomes the time of the save, as with every plan that changes the document. A document with no core properties part gets one. Applied directly in both change modes: Word records no revision for a document property.",
            ),
            (
                "equation.delete",
                "Delete one current equation. A paragraph with other content keeps it; an equation that is all its paragraph holds (a display equation on its own line) takes the paragraph with it, as paragraph.delete does, where paragraph.delete takes that paragraph (not in a table cell, text box or note, which keep an empty paragraph). Tracked: a tracked deletion. Direct: removed.",
            ),
            (
                "equation.replace",
                "Replace one current equation with the LaTeX `latex`, without matching its reconstructed LaTeX. Tracked: the old equation deleted, the new one inserted. Direct: replaced.",
            ),
            (
                "footer.delete",
                "Delete a section's own footer of one kind. Tracked and direct as `header.delete`.",
            ),
            (
                "footer.set",
                "Set the content of a section's footer of one kind, making the footer if the section has none of its own. Tracked and direct as `header.set`.",
            ),
            (
                "header.delete",
                "Delete a section's own header of one kind; the section then shows the header of the section before it, if any. Tracked: the content becomes a tracked deletion and the (then empty) header stays referenced; refused after section 1, where removing a reference changes inheritance. Direct: the reference is removed. A header an earlier op of the plan made goes in either mode, with the w:titlePg (kind first) or even-and-odd setting (kind even, once no section has an even header) its making turned on: making it and deleting it writes nothing.",
            ),
            (
                "header.set",
                "Set the content of a section's header of one kind, making the header if the section has none of its own. Tracked: the old content a tracked deletion and the new a tracked insertion (simple fields written as complex field runs); a new header's part and reference cannot be tracked, so reject-all leaves it empty. `kind: first` records titlePg in a w:sectPrChange; `kind: even` is refused while even/odd headers are off. Direct: replaced, no revision.",
            ),
            (
                "list.set",
                "Assign selected paragraphs to a new or existing list. `remove` explicitly suppresses inherited numbering. Tracked: w:pPrChange, shared with the author's own pending paragraph.format; over another author's it is refused, and in direct mode over any. Rejecting it also removes the list definitions it added once nothing refers to them (definitions the input already left unreferenced stay). Direct: applied, no revision.",
            ),
            (
                "paragraph.delete",
                "Delete the paragraphs `at`, of the body, a header, a footer or a table cell, which keeps at least one. Tracked: content and paragraph mark deleted; accept-all joins the emptied paragraph into the following one, which keeps its properties and its id (at a join the id follows the content, and the deleted paragraph keeps none). A paragraph whose mark cannot join forward (the last of the body, a header, a footer or a cell, one before a table, one ending a section) takes the previous paragraph's mark instead, as Word does: it gets that paragraph's properties, its mark's run properties included (its own in a pPrChange and an rPrChange), and keeps its section properties. Deleting a story's last paragraph removes the previous paragraph's mark, since a story ends with a paragraph: what remains has the previous paragraph's content and properties. Its id is the previous paragraph's when that paragraph has content; when it is empty, the last paragraph's id remains and the previous one's is listed in `deleted`. Where no previous paragraph can join (a table or another author's mark revision before it) it is left empty. Direct: the same edit accepted, no revision. A footnote or endnote whose last reference the paragraph held goes with it in direct mode (and when a tracked deletion of it is accepted); tracked, the deleted reference keeps it.",
            ),
            (
                "paragraph.format",
                "Change the style, alignment, spacing, indents and page break before of one or more paragraphs; what is left out stays. Tracked: a formatting change (w:pPrChange), one for all of the author's own pending changes of the paragraph's format and list; over another author's it is refused, and in direct mode over any.",
            ),
            (
                "paragraph.insert",
                "Insert one paragraph, or with a list `html`, one per item in list order. Each `html` value is one paragraph: either one block element, `<p>` or `<h1>`..`<h6>` as read shows it, whose style (the heading's tag, `data-style` or `class`; a built-in one of Word the document lacks is added) and paragraph CSS become the new paragraph's properties (its `id`, list marker and revision attributes, and an equation's `data-ref`, are ignored), or bare inline content, which is the content alone. Two block elements in one value, or a block element inside inline content, are refused: one paragraph per html value; use the list form for several. A new equation is LaTeX in an element of its own: `html` `Let <equation display=\"inline\">x^2</equation> be the area.` With `as`, a single paragraph is `$<as>`; for a list, `$<as>` is the group (expanded in paragraph lists, its first or last paragraph as an insert anchor) and item N is `$<as>/paragraph:N`. Without `style`, a new paragraph takes the paragraph properties of a paragraph anchor (style, numbering, indents, spacing; not its mark's run properties, section properties or pending changes), as Word's Enter does: inserted into a list it is a list item. After a paragraph whose style names a different next style (a heading), it takes that style instead. Tracked: inserted content and paragraph mark; reject-all removes the paragraph. Direct: inserted, no revision.",
            ),
            (
                "paragraph.join",
                "Join the paragraph `at` with the one after it. The text and objects of both stay as they are, in one paragraph with the second's properties (style, list, alignment) and id, as in Word; the id is the first's when the second is empty. Nothing is put between the texts: text.insert adds a space. Tracked: only the paragraph break is a deletion, and until it is accepted read shows both paragraphs, the first with `data-break-del` and its text live, each still edited by its own id; a paragraph inserted between them is what the first is then joined with; your own tracked split is undone at once, and the paragraph has its id back. A break that is deleted already stays so. Direct: joined, no revision.",
            ),
            (
                "paragraph.replace",
                "Replace the content of the paragraph `at` with `html`. Tracked: old content deleted, new inserted. Direct: replaced, no revision. A <p> or heading replaces the paragraph's CSS: a property read shows on the paragraph that the html leaves out is removed, and the paragraph then inherits it; its layout, such as spacing, stays unless the html states it; bare inline content keeps the paragraph's properties. An html that leaves the paragraph as it is (read's markup sent back) writes nothing in either mode.",
            ),
            (
                "paragraph.split",
                "Split the paragraph `at` in two, just before or after the selected text, or at its start (`before`) or end (`after`) when `select` is omitted. No text or object is rewritten: what comes after the point is the second paragraph, a space at the point too, and both have the paragraph's properties (style, list, alignment); a section break stays with the second. The first keeps the id, and the second gets a new one; when the first is empty, or holds only pending insertions in a paragraph that is not one itself, the second keeps it, and `at` then names the second. `as` names the second either way. A comment or a bookmark around the point goes on in both; a link or a tracked change around it becomes two, and stays two when the split is undone. Tracked: only the new paragraph break is an insertion; where you joined two paragraphs with content in a tracked change, a split at that point undoes the join instead. Direct: split, no revision.",
            ),
            (
                "revision.accept",
                "Accept revisions: one (`at: \"revision:7\"`), all of them (`all`), or those of the listed body paragraphs (`at` a paragraph list: their content, paragraph mark and property changes, their text boxes' included; not row, cell or table changes); `author` narrows `all` or the paragraphs to that author's revisions. Accepting a paragraph mark's revision can join the paragraph with the next one. When the file holds an id on more than one revision, `read --kind revisions` lists the first as `revision:N`, the next as `revision:N~2`, and so on; the `~k` is counted when the op runs. Settles revisions in both change modes; it writes none.",
            ),
            (
                "revision.convert_to_formatting",
                "Turn tracked changes into amendment formatting (37 CFR 1.121): an insertion's text stays, underlined; a deletion's text comes back, struck through; no revision is left. A deleted paragraph mark stays (the paragraph's struck text keeps its own line); an inserted paragraph stays with its text underlined; inserted and deleted table rows stay, their text underlined or struck. Formatting, table and section property changes have no amendment form and are accepted. Moves convert as deletion (source) and insertion (destination). Where struck and underlined text meet with a word character on both sides (a replaced word, whose redline shares one surrounding space), one plain space goes between them: \"~~attached~~ <u>secured</u>\", as in MPEP 714 examples; none is added next to whitespace or untouched punctuation, or for a pure insertion or deletion. Existing underline and strike are kept. `all` converts every revision, `at` one revision (`revision:7`) or those in the listed body paragraphs, `author` those of one author. When the file holds an id on more than one revision, `read --kind revisions` lists the first as `revision:N`, the next as `revision:N~2`, and so on; the `~k` is counted when the op runs. Settles revisions, so it writes none of its own in either change mode.",
            ),
            (
                "revision.reject",
                "Reject revisions: one (`at: \"revision:7\"`), all of them (`all`), or those of the listed body paragraphs (`at` a paragraph list: their content, paragraph mark and property changes, their text boxes' included; not row, cell or table changes); `author` narrows `all` or the paragraphs to that author's revisions. Rejecting a paragraph mark's revision can join the paragraph with the next one. When the file holds an id on more than one revision, `read --kind revisions` lists the first as `revision:N`, the next as `revision:N~2`, and so on; the `~k` is counted when the op runs. Settles revisions in both change modes; it writes none.",
            ),
            (
                "row.delete",
                "Delete `count` rows from the row `at`. Tracked: a row insertion or deletion (w:trPr/w:ins|w:del, deleted cell content; the author's own inserted rows go outright). Direct: applied, no revision.",
            ),
            (
                "row.format",
                "Change the row's height, repetition as a header and page breaks; what is left out stays. Tracked: a formatting change (w:trPrChange).",
            ),
            (
                "row.insert",
                "Insert `count` rows before or after the row `at`. `cells` fills the new row from the left with the html a `table.insert` cell takes, for `count` 1. With `as`, new row N is `$<as>/row:N` and its cell M `$<as>/row:N/cell:M`. Tracked: a row insertion or deletion (w:trPr/w:ins|w:del, deleted cell content; the author's own inserted rows go outright). Direct: applied, no revision. A new row takes the row properties of the row `at` (its height, repeating as a header) and its cells' widths, columns spanned, shading, borders and vertical alignment. Refused where cells merged down cross the place, and beside a row that leaves out cells at its start or end.",
            ),
            (
                "section.set_boundary",
                "Make a paragraph end a section, or stop it ending one. A new section starts as a copy of the one it was split from, its headers and footers included; a section taken away joins the one after it, which keeps its own properties. Direct only.",
            ),
            (
                "section.set_first_page",
                "Give the section's first page its own header and footer, or not. Tracked: a formatting change (w:sectPrChange).",
            ),
            (
                "section.set_layout",
                "Change the section's page size, columns, start and page numbers; what is left out stays. Tracked: a formatting change (w:sectPrChange).",
            ),
            (
                "section.set_margins",
                "Change the section's margins; what is left out stays. Tracked: a formatting change (w:sectPrChange).",
            ),
            (
                "table.delete",
                "Delete the table. Tracked: every row a tracked deletion. Direct: removed, no revision.",
            ),
            (
                "table.format",
                "Change the table's width, columns, borders, padding, alignment and style; what is left out stays. Tracked: a formatting change (w:tblPrChange).",
            ),
            (
                "table.insert",
                "Insert a table. `cells` gives its rows, each a list of cells with the inline content `paragraph.insert`'s `html` accepts, and the table has as many rows and columns as they need. For an empty table give `rows` and `columns` instead. With `as`, the table is `$<as>` and cell M of row N `$<as>/row:N/cell:M` for later operations. Tracked: an inserted table (every row w:trPr/w:ins, cell content w:ins); refused as the last block of a table cell. Direct: inserted, no revision. Beside another table an empty paragraph goes between the two, as Word shows tables that touch as one. Without `column_widths` each column is 120 points wide and Word fits it to its content. The table has no borders: table.format `borders` gives it some.",
            ),
            (
                "text.format",
                "Change the formatting of the selected text; what is left out stays. Tracked: a formatting change (w:rPrChange).",
            ),
            (
                "text.insert",
                "Insert `with` (or `html`: text and new footnotes and endnotes) at an insertion point: just before or after the selected text, or at the start (`before`) or end (`after`) of the paragraph when `select` is omitted. Beside `select` the new text joins no comment or bookmark that starts or ends there: before the text it stands before what starts with it, after the text after what ends with it. Tracked: w:ins. Direct: inserted, no revision.",
            ),
            (
                "text.replace",
                "Replace the selected text with `with`, which takes its place in the comments and bookmarks around it. A selection that crosses one end of a comment is refused; one that holds a whole comment is taken in direct mode, and the comment stays on the new text. Tracked: w:del / w:ins (the author's own pending insertion is edited in place). Direct: replaced, no revision. The new text takes the formatting of the first selected character and, when that character is in a link, goes into the link; a link left without content is removed, in both modes (its relationship stays).",
            ),
            (
                "text.revise",
                "Make several exact replacements inside one bounded scope: the paragraph `at`, the unique `within` span (in `at`, or anywhere in the body with `all`), or the whole body (`all: true`). Every edit resolves against the scope as it stands when this operation starts. Tracked: w:del / w:ins per edit. Direct: replaced, no revision.",
            ),
        ])
    });

#[cfg(test)]
mod tests {
    /// Every operation's description opens with what the operation does, not
    /// with how its change is recorded.
    #[test]
    fn a_summary_says_what_the_operation_does() {
        for op in crate::ops() {
            let doc = op.description();
            let first = doc.split([' ', ':']).next().unwrap_or_default();
            let modes = ["", "Tracked", "Direct", "Applied", "In", "The", "A", "One"];
            assert!(!modes.contains(&first), "{}: {doc}", op.name);
        }
    }
}
