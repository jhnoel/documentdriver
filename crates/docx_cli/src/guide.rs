//! How to work with a Word document: the part of `docx help` below the
//! commands.
use cli::{Example, Guide};

/// The guide of docx.
pub(crate) const GUIDE: Guide = Guide {
    when: "Read, edit, compare and create Word documents (.docx): change text with or without tracked changes, comments, tables, lists, headers, footers, sections and styles. Use it whenever a Word document is to be read or changed.",
    reading: "shows the document; --format text is its HTML alone, --ids adds addresses.",
    addresses: "Words need no address: an edit finds its select in the document when it is
there once, and lists the places when it is not. Other changes take the ids
find shows, and read with --ids: 0A1B2C3D (a paragraph), table:1,
table:1/row:2, table:1/row:2/cell:1, section:final, comment:0. A paragraph's
id stays when others are added or removed; table:2 and row:3 are places in
the document as it was read.",
    plan: r#"{"change_mode": "track", "author": "Ada", "ops": [...]}"#,
    tasks: &[
        ("change words, a date, a price", &["text.replace"]),
        ("rewrite a paragraph", &["paragraph.replace"]),
        ("add a paragraph, heading, list item", &["paragraph.insert"]),
        ("remove a paragraph", &["paragraph.delete"]),
        (
            "split or join paragraphs",
            &["paragraph.split", "paragraph.join"],
        ),
        ("bold, colour, size, highlight", &["text.format"]),
        ("heading, alignment, spacing", &["paragraph.format"]),
        ("make a list, change its numbers", &["list.set"]),
        ("add a table", &["table.insert"]),
        (
            "add or remove a table's rows",
            &["row.insert", "row.delete"],
        ),
        (
            "fill, borders, merged cells",
            &["cell.format", "table.format", "cell.merge"],
        ),
        (
            "comment, answer, resolve",
            &["comment.add", "comment.reply", "comment.set_status"],
        ),
        (
            "accept or reject tracked changes",
            &["revision.accept", "revision.reject"],
        ),
        ("header, footer, page number", &["header.set", "footer.set"]),
        (
            "margins, paper, landscape",
            &["section.set_margins", "section.set_layout"],
        ),
        ("title, author, keywords", &["document.set_properties"]),
        ("a new document", &["create"]),
        ("what changed between two files", &["diff"]),
    ],
    common: &[
        "text.replace",
        "text.insert",
        "text.format",
        "paragraph.insert",
        "paragraph.replace",
        "paragraph.delete",
        "paragraph.format",
        "table.insert",
        "row.insert",
        "comment.add",
        "header.set",
        "footer.set",
    ],
    calls: &[
        (
            "read all the documents of a task",
            &["read a.docx --format text", "read b.docx --format text"],
        ),
        (
            "look at the places of two terms",
            &[
                "find a.docx \"30 days\" --format text",
                "find a.docx \"notice\" --format text",
            ],
        ),
    ],
    examples: &[
        Example {
            title: "change a term as a tracked change, and say why in a comment",
            commands: &["apply in.docx plan.json -o out.docx"],
            plan: r#"
{"author": "Ada", "change_mode": "track", "ops": [
  {"op": "text.replace", "select": "within 30 days", "with": "within 45 days"},
  {"op": "comment.add", "select": "within 45 days",
   "text": "Agreed on Monday."}
]}"#,
            html: false,
        },
        Example {
            title: "add a paragraph and a table, without tracking",
            commands: &["apply in.docx plan.json -o out.docx"],
            plan: r##"
{"change_mode": "direct", "ops": [
  {"op": "paragraph.insert", "at": "0A1B2C3D", "position": "after", "as": "intro",
   "html": "<p>The prices are <b>fixed</b> for a year:</p>"},
  {"op": "table.insert", "at": "$intro", "position": "after", "as": "prices",
   "header": true, "cells": [["Item", "Price"], ["Paper", "12.00"]]},
  {"op": "cell.format", "at": "$prices/row:1/cell:1", "fill": "#DDEBF7"}
]}"##,
            html: false,
        },
        Example {
            title: "a new document, its whole body written as HTML",
            commands: &[
                "create --html body.html -o out.docx",
                "read out.docx --format text",
            ],
            plan: r##"
<footer><p>Page <page-number></page-number></p></footer>
<h1>Review</h1>
<p>Two points need an <b>answer</b> before <span style="color:#C00000">1 May</span>.</p>
<ol><li>The price</li><li>The term<ul><li>its start</li></ul></li></ol>
<table>
  <tr><th style="background-color:#DDEBF7">Clause</th><th style="background-color:#DDEBF7">Risk</th></tr>
  <tr><td>4.2</td><td>High</td></tr>
</table>"##,
            html: true,
        },
    ],
    mistakes: &[
        "Every plan states change_mode, \"track\" or \"direct\"; one that tracks or\ncomments also states author. Track when the reader is to see the changes.",
        "select is text of one paragraph, exactly as it reads after the changes\nmade so far. When it is there more than once, make it longer, add\nat or occurrence (from 1), or \"all\": true.",
        "read shows formatting only where it differs from the paragraph's style\n(--kind styles) and leaves layout such as spacing out (--layout). A long\ndocument reads in pages: --limit and --offset, or --around an address find\ngave.",
        "text.replace takes plain text in with, and keeps the formatting; to\nreplace with formatted content use text.insert or paragraph.replace.",
        "In a plan a list item is a paragraph: next to another item, paragraph.insert\nwith the bare text as html makes one more; list.set makes a list of\nparagraphs. <ul><li> is for create.",
        "Colours are #RRGGBB in upper case, lengths are points (72 to an inch).",
    ],
};
