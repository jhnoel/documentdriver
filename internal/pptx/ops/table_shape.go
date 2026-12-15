package ops

import (
	"errors"
	"fmt"
	"hash/fnv"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/prop"
)

// maxLines bounds count on the row and column operations, as docx bounds
// its structural edits.
const maxLines = 1000

// RowInsertSpec is row.insert: count empty rows before or after the row
// at, a table row such as slide3/s17/row:2.
type RowInsertSpec struct {
	At    string      `json:"at" doc:"A table row, such as slide3/s17/row:2 (1-based, as read lists the table's cells)."`
	Pos   Opt[string] `json:"position" plan:"needed" enum:"before,after"`
	Count Opt[int]    `json:"count" doc:"How many rows, 1 to 1000; default 1."`
}

// RowDeleteSpec is row.delete: count rows from the row at.
type RowDeleteSpec struct {
	At    string   `json:"at" doc:"A table row, such as slide3/s17/row:2: the first row deleted."`
	Count Opt[int] `json:"count" doc:"How many rows, 1 to 1000; default 1."`
}

// ColumnInsertSpec is column.insert: count empty columns before or after
// the grid column at, such as slide3/s17/column:2.
type ColumnInsertSpec struct {
	At    string      `json:"at" doc:"A table's grid column, such as slide3/s17/column:2 (1-based; cell:C of a row is column C)."`
	Pos   Opt[string] `json:"position" plan:"needed" enum:"before,after"`
	Count Opt[int]    `json:"count" doc:"How many columns, 1 to 1000; default 1."`
}

// ColumnDeleteSpec is column.delete: count grid columns from the column
// at.
type ColumnDeleteSpec struct {
	At    string   `json:"at" doc:"A table's grid column, such as slide3/s17/column:2: the first column deleted."`
	Count Opt[int] `json:"count" doc:"How many columns, 1 to 1000; default 1."`
}

// opName returns "row.insert" for a RowInsertSpec operation.
func (*RowInsertSpec) opName() string { return "row.insert" }

// opName returns "row.delete" for a RowDeleteSpec operation.
func (*RowDeleteSpec) opName() string { return "row.delete" }

// opName returns "column.insert" for a ColumnInsertSpec operation.
func (*ColumnInsertSpec) opName() string { return "column.insert" }

// opName returns "column.delete" for a ColumnDeleteSpec operation.
func (*ColumnDeleteSpec) opName() string { return "column.delete" }

// lineSuffix splits a row or column address, slide3/s17/row:2 or
// $name/column:3, into the object's address and the 1-based line. l
// names the suffix wanted; any other suffix, or none, is an error.
func lineSuffix(at string, l edit.Line) (string, int, error) {
	key := "/" + l.String() + ":"
	example := "slide3/s17" + key + "2"
	i := strings.LastIndex(at, "/")
	if i < 0 || !strings.HasPrefix(at[i:], key) {
		return "", 0, fmt.Errorf("%q is not a table %s; give one such as %s", at, l, example)
	}
	n, err := positive(at[i+len(key):])
	if err != nil {
		return "", 0, fmt.Errorf("%q: %ss count from 1, with no leading zero, such as %s", at, l, example)
	}
	return at[:i], n, nil
}

// lineOp compiles a row or column operation's address and count: the
// slide and object of the table, the line and the count (default 1).
func (c *compiler) lineOp(at string, l edit.Line, count Opt[int]) (slide, id string, line, n int) {
	obj, line, err := lineSuffix(at, l)
	if err != nil {
		c.fail("at", "%v", err)
	} else {
		slide, id, _ = c.addr("at", obj, true)
	}
	n = 1
	if count.Set {
		n = count.V
		if n < 1 || n > maxLines {
			c.fail("count", "count is 1 to %d, not %d", maxLines, n)
		}
	}
	return slide, id, line, n
}

// position compiles an insert's required position, before or after.
func (c *compiler) position(pos Opt[string], at string) bool {
	switch {
	case !pos.Set:
		c.check(fmt.Errorf("%w: position (before or after %s)", ErrMissing, at))
	case pos.V != "before" && pos.V != "after":
		c.fail("position", "position is before or after, not %q", pos.V)
	}
	return pos.V == "after"
}

// LineInsert is row.insert or column.insert: Count empty rows (or
// columns) before or after line At (1-based) of the table frame Target
// on Slide (edit.Workspace.InsertLines).
type LineInsert struct {
	Slide, Target string
	Line          edit.Line
	At, Count     int
	After         bool
	Units         prop.Units // the plan's, for the sizes in messages
}

// Name implements Op.
func (o *LineInsert) Name() string { return o.Line.String() + ".insert" }

// apply inserts the rows or columns.
func (o *LineInsert) apply(t *Tx) error {
	ref, err := t.resolve(o.Slide, o.Target)
	if err != nil {
		return err
	}
	if err := t.ws.InsertLines(ref, o.Line, o.At, o.Count, o.After, t.lineID); err != nil {
		return tableErr(lineAddr(o.Slide, o.Target, o.Line, o.At), o.Units, err)
	}
	t.logInsert(ref, o.Line, o.At, o.Count, o.After)
	return nil
}

// LineDelete is row.delete or column.delete: Count rows (or columns)
// from line At (1-based) of the table frame Target on Slide
// (edit.Workspace.DeleteLines).
type LineDelete struct {
	Slide, Target string
	Line          edit.Line
	At, Count     int
	Units         prop.Units // the plan's, for the sizes in messages
}

// Name implements Op.
func (o *LineDelete) Name() string { return o.Line.String() + ".delete" }

// apply deletes the rows or columns.
func (o *LineDelete) apply(t *Tx) error {
	ref, err := t.resolve(o.Slide, o.Target)
	if err != nil {
		return err
	}
	if err := t.ws.DeleteLines(ref, o.Line, o.At, o.Count); err != nil {
		return tableErr(lineAddr(o.Slide, o.Target, o.Line, o.At), o.Units, err)
	}
	t.logDelete(ref, o.Line, o.At, o.Count)
	return nil
}

// tableErr classifies a table edit's failure at the address the plan
// wrote (addr): a size outside its schema range (edit.SizeError) is
// unreadable_target when the file stores it and operation_failed when
// the edit would write it, both at at and in the plan's units u; an
// unreadable grid is unreadable_target at at, a merge the delete would
// cut or a delete of every line operation_failed at at, an object that
// is not a table or a line it lacks not_found at at (addrNotFound),
// each worded without the edit layer's prefix; the rest stand.
func tableErr(addr string, u prop.Units, err error) error {
	var se *edit.SizeError
	if errors.As(err, &se) {
		why := addr + ": " + se.Describe(func(v float64) string { return u.Length(v) + " " + unitName(u) })
		if se.Stored {
			e := cli.Errorf(cli.CodeUnreadableTarget, "at", "the target stores a value this operation needs in a form that cannot be read")
			e.Detail, e.Cause = why, err
			return e
		}
		e := cli.Errorf(cli.CodeOperationFailed, "at", "%s", why)
		e.Cause = err
		return e
	}
	switch {
	case errors.Is(err, edit.ErrTableUnreadable):
		e := cli.Errorf(cli.CodeUnreadableTarget, "at", "the target stores a value this operation needs in a form that cannot be read")
		e.Detail, e.Cause = addr+": "+strings.TrimPrefix(err.Error(), "edit: "), err
		return e
	case errors.Is(err, edit.ErrMergeCut), errors.Is(err, edit.ErrLastLine):
		e := cli.Errorf(cli.CodeOperationFailed, "at", "%s", strings.TrimPrefix(err.Error(), "edit: "))
		e.Cause = err
		return e
	}
	return addrNotFound("at", addr, err)
}

// unitName names u as messages write a length: "pt" or "EMU".
func unitName(u prop.Units) string {
	if u == prop.EMU {
		return "EMU"
	}
	return "pt"
}

// lineAddr returns a row or column address as a plan writes it
// (slide3/s17/row:2, $t/column:1).
func lineAddr(slide, id string, l edit.Line, at int) string {
	return written(slide, id) + "/" + l.String() + ":" + strconv.Itoa(at)
}

// lineID returns the a16:rowId or a16:colId value for key (edit.LineIDs):
// FNV-1a over a salt and the key. The salt is one GUID from the
// transaction's id source, drawn when the plan first needs an id, so a
// fixed source gives the same ids and the real one ids no other plan
// shares (PowerPoint's ids look random), and an operation's ids do not
// depend on how many other operations of the plan drew GUIDs before it.
func (t *Tx) lineID(key string) uint32 {
	if t.lineSalt == "" {
		t.lineSalt = t.ids().GUID()
	}
	h := fnv.New32a()
	h.Write([]byte(t.lineSalt + "/" + key))
	return h.Sum32()
}
