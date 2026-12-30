---
name: xlsx
description: "Read, edit and create Excel workbooks (.xlsx): values, formulas, number formats, rows and columns, sheets, tables, filters, validation, conditional formats, names and comments. Use it whenever an Excel file is to be read or changed. Uses the documentdriver program."
---

xlsx reads and edits Excel workbooks: cells, formulas, sheets, names and formats.

usage: documentdriver xlsx <command> [arguments]

commands:
  read     show the workbook, or the cells of a sheet or range
  find     list the cells whose value or formula contains the query
  apply    apply a plan of operations, all or nothing
  create   write a new workbook, optionally with a plan applied
  help     help [<command>|addresses|aliases|errors|hazards|ops|plans|results|schema|values|<op>]...

How to work:
  1. documentdriver xlsx read in.xlsx
     shows the document and the address of everything in it.
  2. Write plan.json, the operations in order:
     {"ops": [...]}
     One plan can hold every change; an operation that makes something
     names it with "as", and later ones write $name for it.
  3. documentdriver xlsx apply in.xlsx plan.json -o out.xlsx
     writes the result, or nothing when any operation is refused: an error
     names the field at fault (ops[2].at) and what it takes. Without -o the
     document is replaced; with --dry-run nothing is written.
  4. The result's changed shows each thing as it is now, and hazards what is
     wrong with the document. Compare them with what was asked; there is no
     need to read the document again.

Addresses are written as in Excel, always with the sheet: Budget!B2,
Budget!A1:D9, Budget!5:7 (rows), Budget!C:C (columns), 'Q1 plan'!B2; and
sheet:Budget (a sheet), name:Tax. read alone lists the sheets;
read --sheet sheet:Budget shows the cells of one.

What was asked, and what does it:
  one value or formula               cell.set
  a block of values and formulas     range.set
  empty cells                        range.clear
  words inside cells                 text.replace
  add or remove rows, columns        row.insert, row.delete, column.insert, column.delete
  bold, fill, number format, border  range.format
  column width, row height, hide     column.format, row.format
  add, copy, rename a sheet          sheet.add, sheet.duplicate, sheet.rename
  freeze the header row              sheet.set
  a drop-down list, allowed values   range.set_validation
  colour cells by their value        range.set_conditional_format
  filter, a table with a header      range.set_auto_filter, table.add
  a name for a range                 name.add
  a link                             range.set_hyperlink
  add, change, remove a comment      comment.add, comment.set, comment.delete
  a new workbook                     create

Fields of common operations, optional ones in brackets:
  cell.set: at, value
  range.set: at, values
  range.format: at [number_format, bold, italic, underline, color, fill, align, valign, wrap, border, border_color]
  column.format: at [width, hidden]
  row.insert: at, position (before|after) [count]
  sheet.add: name [as, to, position]
  sheet.rename: at, name
  sheet.set: at [state, freeze]
  text.replace: at, select, with [occurrence, all]

In one call:
  make a workbook with one plan, and read it back
    documentdriver xlsx create plan.json -o out.xlsx &&
    documentdriver xlsx read out.xlsx --sheet sheet:Orders

Example: a new workbook with values, formulas and formats
  documentdriver xlsx create plan.json -o out.xlsx
  documentdriver xlsx read out.xlsx --sheet sheet:Orders
with this plan.json:
  {"ops": [
    {"op": "sheet.rename", "at": "sheet:Sheet1", "name": "Orders"},
    {"op": "range.set", "at": "Orders!A1:D3", "values": [
      ["Item", "Price", "Quantity", "Total"],
      ["Paper", 12, 3, "=B2*C2"],
      ["Ink", 30, 2, "=B3*C3"]]},
    {"op": "range.format", "at": "Orders!A1:D1", "bold": true, "fill": "#DDEBF7"},
    {"op": "range.format", "at": "Orders!B2:B3", "number_format": "#,##0.00"}
  ]}

Example: add a row below row 3, and a sum under the column
  documentdriver xlsx read in.xlsx --sheet sheet:Orders
  documentdriver xlsx apply in.xlsx plan.json -o out.xlsx
with this plan.json:
  {"ops": [
    {"op": "row.insert", "at": "Orders!3:3", "position": "after"},
    {"op": "range.set", "at": "Orders!A4:D4", "values": [["Toner", 80, 1, "=B4*C4"]]},
    {"op": "cell.set", "at": "Orders!D5", "value": "=SUM(D2:D4)"}
  ]}

Easily got wrong:
  - The operations run in order: after row.insert the rows below have new
    numbers, and the next operation uses those.
  - Numbers are JSON numbers, not "12", which stays text; a date is
    {"date": "2024-03-01"}; text that starts with = is a formula.
  - values has a list for every row of the range, each as long as it is wide;
    null empties a cell.
  - Colours are #RRGGBB.
  - Formulas have no value until Excel opens the file (the hazard
    stale_values says so); --recalc computes them when LibreOffice is there.
    A name or a sheet that does not exist in a formula is not reported.

Where to go next:
  documentdriver xlsx help ops        every operation with its fields, one line each
  documentdriver xlsx help <op>       one operation: its fields and what it refuses
  documentdriver xlsx help <command>  one command and its flags

documentdriver xlsx --version prints the tool, its release and the formats.
A command prints one JSON result on stdout; on failure one errors object
on stderr and exit 1 (2 for a wrong command line).
