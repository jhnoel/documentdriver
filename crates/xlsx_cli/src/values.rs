/// valuesHelp is `xlsx help values`: the cell value forms of the draft
/// contract's §7a, as read shows them and plans will take them.
pub(crate) fn values_help() -> String {
    r##"Cell values are JSON, the same in read output and in plans:

  number      1200, 0.5, -3e-7: the shortest form that reads back to the
              same double. NaN and infinities are refused.
  text        "Item", "" for an empty string; at most 32,767 characters.
              Text that starts with = is {"text":"=literal"}.
  boolean     true, false
  error       {"error":"#N/A"}, one of Excel's error values
  date        {"date":"2024-03-01"}, {"date":"2024-03-01T13:30:00"}
  time        {"time":"13:30:00"}
  formula     in a plan, a string that starts with =: "=B2+C2"; at most
              8,192 characters
  empty       null, in range.set only: the cell is left empty

A plan cannot write a new dynamic-array formula (=SEQUENCE(3)) or a
reference to a spill (A1#). A value that breaks these forms (a date the
calendar does not have, an unknown error, a formula that does not parse)
is invalid_operation at the value: ops[0].value, ops[1].values[2][0].

Dates and times come from the cell's number format and the workbook's
date system (1900 or 1904). A duration format such as [h]:mm, a serial
below 61 in the 1900 system (before 1900-03-01, where Excel's calendar
is wrong) and a serial no date can show stay plain numbers, with a note.

In read's cells view a formula cell is {"f":"=B2+C2","v":2400}; v is the
value the file stored and is left out when it stored none. The values
view shows v alone, the formulas view f alone ("=B2+C2"). Formulas are
shown as Excel shows them; a cell that shares a formula with others
shows its own formula written out.

A dynamic-array formula fills (spills into) the cells of its range: its
own cell shows the formula, each other cell {"v":3,"spill":"Budget!A1"},
naming the formula's cell. A legacy array formula (Ctrl+Shift+Enter) is
shown the same way with "array":"cse" on its own cell and on the others;
a data table with "array":"data_table". The values view leaves these
marks out. An array formula whose kind the file does not say has "spill"
only, and a note. Rich text is shown as its plain
text."##
        .into()
}
