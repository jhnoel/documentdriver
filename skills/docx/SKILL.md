---
name: docx
description: "Read, edit, compare and create Word documents (.docx): change text with or without tracked changes, comments, tables, lists, headers, footers, sections and styles. Use it whenever a Word document is to be read or changed. Uses the documentdriver program."
---

docx reads and edits Word documents: text, tables, sections, comments,
tracked changes and equations. It leaves everything it did not target untouched.

usage: documentdriver docx <command> [arguments]

commands:
  read     show the document, or one kind of thing in it
  find     list the paragraphs whose text contains the query
  apply    apply a plan of operations, all or nothing
  diff     show what turns one document into the other
  validate list every fault in the document
  xml      list the parts, or print the XML of a part, a paragraph or a table
  create   write a new document, optionally with a plan applied
  help     help [<command>|addresses|aliases|errors|html|ops|plans|results|schema|values|<op>]...

How to work:
  1. documentdriver docx read in.docx
     shows the document; --format text is its HTML alone, --ids adds addresses.
  2. Write plan.json, the operations in order:
     {"change_mode": "track", "author": "Ada", "ops": [...]}
     One plan can hold every change; an operation that makes something
     names it with "as", and later ones write $name for it.
  3. documentdriver docx apply in.docx plan.json -o out.docx
     writes the result, or nothing when any operation is refused: an error
     names the field at fault (ops[2].at) and what it takes. Without -o the
     document is replaced; with --dry-run nothing is written.
  4. The result's changed shows each thing as it is now, and hazards what is
     wrong with the document. Compare them with what was asked; there is no
     need to read the document again.

Words need no address: an edit finds its select in the document when it is
there once, and lists the places when it is not. Other changes take the ids
find shows, and read with --ids: 0A1B2C3D (a paragraph), table:1,
table:1/row:2, table:1/row:2/cell:1, section:final, comment:0. A paragraph's
id stays when others are added or removed; table:2 and row:3 are places in
the document as it was read.

What was asked, and what does it:
  change words, a date, a price        text.replace
  rewrite a paragraph                  paragraph.replace
  add a paragraph, heading, list item  paragraph.insert
  remove a paragraph                   paragraph.delete
  split or join paragraphs             paragraph.split, paragraph.join
  bold, colour, size, highlight        text.format
  heading, alignment, spacing          paragraph.format
  make a list, change its numbers      list.set
  add a table                          table.insert
  add or remove a table's rows         row.insert, row.delete
  fill, borders, merged cells          cell.format, table.format, cell.merge
  comment, answer, resolve             comment.add, comment.reply, comment.set_status
  accept or reject tracked changes     revision.accept, revision.reject
  header, footer, page number          header.set, footer.set
  margins, paper, landscape            section.set_margins, section.set_layout
  title, author, keywords              document.set_properties
  a new document                       create
  what changed between two files       diff

Fields of common operations, optional ones in brackets:
  text.replace: select, with [at, occurrence, all, redline]
  text.insert: position (before|after) [at, select, occurrence, with, html]
  text.format: select [at, occurrence, style, bold, italic, underline, strike, superscript, subscript, color, highlight, font_size, clear]
  paragraph.insert: at, position (before|after) [html, style, as]
  paragraph.replace: at, html [delete, redline]
  paragraph.delete: at
  paragraph.format: at [style, alignment, indent_left, indent_right, first_line_indent, space_before, space_after, line_spacing, page_break_before, clear]
  table.insert: at, position (before|after) [cells, rows, columns, column_widths, header, as]
  row.insert: at, position (before|after) [count, cells, as]
  comment.add: text [at, select, occurrence, to, to_select, to_occurrence]
  header.set: at, html [kind, delete, redline]
  footer.set: at, html [kind, delete, redline]

In one call:
  read all the documents of a task
    documentdriver docx read a.docx --format text &&
    documentdriver docx read b.docx --format text
  look at the places of two terms
    documentdriver docx find a.docx "30 days" --format text &&
    documentdriver docx find a.docx "notice" --format text

Example: change a term as a tracked change, and say why in a comment
  documentdriver docx apply in.docx plan.json -o out.docx
with this plan.json:
  {"author": "Ada", "change_mode": "track", "ops": [
    {"op": "text.replace", "select": "within 30 days", "with": "within 45 days"},
    {"op": "comment.add", "select": "within 45 days",
     "text": "Agreed on Monday."}
  ]}

Example: add a paragraph and a table, without tracking
  documentdriver docx apply in.docx plan.json -o out.docx
with this plan.json:
  {"change_mode": "direct", "ops": [
    {"op": "paragraph.insert", "at": "0A1B2C3D", "position": "after", "as": "intro",
     "html": "<p>The prices are <b>fixed</b> for a year:</p>"},
    {"op": "table.insert", "at": "$intro", "position": "after", "as": "prices",
     "header": true, "cells": [["Item", "Price"], ["Paper", "12.00"]]},
    {"op": "cell.format", "at": "$prices/row:1/cell:1", "fill": "#DDEBF7"}
  ]}

Example: a new document, its whole body written as HTML
  documentdriver docx create --html body.html -o out.docx
  documentdriver docx read out.docx --format text
with this body.html:
  <footer><p>Page <page-number></page-number></p></footer>
  <h1>Review</h1>
  <p>Two points need an <b>answer</b> before <span style="color:#C00000">1 May</span>.</p>
  <ol><li>The price</li><li>The term<ul><li>its start</li></ul></li></ol>
  <table>
    <tr><th style="background-color:#DDEBF7">Clause</th><th style="background-color:#DDEBF7">Risk</th></tr>
    <tr><td>4.2</td><td>High</td></tr>
  </table>

Easily got wrong:
  - Every plan states change_mode, "track" or "direct"; one that tracks or
    comments also states author. Track when the reader is to see the changes.
  - select is text of one paragraph, exactly as it reads after the changes
    made so far. When it is there more than once, make it longer, add
    at or occurrence (from 1), or "all": true.
  - read shows formatting only where it differs from the paragraph's style
    (--kind styles) and leaves layout such as spacing out (--layout). A long
    document reads in pages: --limit and --offset, or --around an address find
    gave.
  - text.replace takes plain text in with, and keeps the formatting; to
    replace with formatted content use text.insert or paragraph.replace.
  - In a plan a list item is a paragraph: next to another item, paragraph.insert
    with the bare text as html makes one more; list.set makes a list of
    paragraphs. <ul><li> is for create.
  - Colours are #RRGGBB in upper case, lengths are points (72 to an inch).

Where to go next:
  documentdriver docx help ops        every operation with its fields, one line each
  documentdriver docx help <op>       one operation: its fields and what it refuses
  documentdriver docx help <command>  one command and its flags

documentdriver docx --version prints the tool, its release and the formats.
A command prints one JSON result on stdout; on failure one errors object
on stderr and exit 1 (2 for a wrong command line).
