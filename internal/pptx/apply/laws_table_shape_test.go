package apply

import (
	"encoding/json"
	"errors"
	"fmt"
	"math/rand/v2"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// The laws of row.insert, row.delete, column.insert and column.delete.
// A target is a table frame (slide3/s17) whose grid, widths, heights and
// stored size read shows; its value is that shape. The value carries
// the operations that make it (Set returns them): read gives an insert
// and the delete of what it inserted, which must write nothing (the
// identity law); Vary picks one operation and computes the shape it
// leads to with an oracle written here from the contract, not from the
// implementation (spans grow when an insertion falls strictly inside
// them and shrink by the lines deleted from them; new cells are empty).

// gridCell is one cell of a shape: merged away, or its text (E for a
// cell whose html shows no text) and spans; N for a cell without a text
// body.
type gridCell struct {
	merged bool
	text   string
	cs, rs int
}

// gridShape is a table's shape as read shows it, in EMU: the stored
// frame size, widths, heights and cells; and the plan operations that
// produce it from the table as read.
type gridShape struct {
	w, h       float64
	cols, rows []float64
	cells      [][]gridCell
	ops        []map[string]any
}

// tagRE matches an html tag.
var tagRE = regexp.MustCompile(`<[^>]*>`)

// showShape renders a shape for comparison.
func showShape(g gridShape) string {
	var b strings.Builder
	fmt.Fprintf(&b, "frame %v x %v; cols %v; rows %v;", g.w, g.h, g.cols, g.rows)
	for _, row := range g.cells {
		b.WriteString(" [")
		for k, c := range row {
			if k > 0 {
				b.WriteString(" | ")
			}
			switch {
			case c.merged:
				b.WriteString("M")
			default:
				b.WriteString(c.text)
				if c.cs > 1 {
					fmt.Fprintf(&b, " cs%d", c.cs)
				}
				if c.rs > 1 {
					fmt.Fprintf(&b, " rs%d", c.rs)
				}
			}
		}
		b.WriteString("]")
	}
	return b.String()
}

// shapeOf builds the shape of a read table.
func shapeOf(o *model.Object) gridShape {
	g := gridShape{w: o.Stored.W, h: o.Stored.H, cols: slices.Clone(o.Table.Cols), rows: slices.Clone(o.Table.Rows)}
	for _, row := range o.Table.Cells {
		var r []gridCell
		for _, c := range row {
			gc := gridCell{merged: c.Merged, cs: c.ColSpan, rs: c.RowSpan, text: "N"}
			if c.HasText {
				gc.text = c.HTML
				if strings.TrimSpace(tagRE.ReplaceAllString(c.HTML, "")) == "" {
					gc.text = "E"
				}
			}
			r = append(r, gc)
		}
		g.cells = append(g.cells, r)
	}
	return g
}

// lawTables returns every table of the deck at path whose grid, widths,
// heights and stored size read shows, slide by slide in paint order,
// each with the identity pair: a row inserted after row 1 and deleted.
func lawTables(path string) ([]laws.Value[gridShape], error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return nil, err
	}
	var out []laws.Value[gridShape]
	for _, part := range d.Slides {
		s, err := d.ReadSlide(part)
		if err != nil {
			continue
		}
		for _, o := range s.Objects {
			if o.Table == nil || o.Table.Cells == nil || o.Table.Cols == nil || o.Table.Rows == nil || o.Stored == nil || len(o.Table.Cells) == 0 {
				continue
			}
			at := s.Name + "/" + o.ID
			g := shapeOf(o)
			g.ops = []map[string]any{
				{"op": "row.insert", "at": at + "/row:1", "position": "after"},
				{"op": "row.delete", "at": at + "/row:2"},
			}
			out = append(out, laws.Value[gridShape]{Target: laws.Target{Part: part, Addr: at}, V: g})
		}
	}
	return out, nil
}

// lawShapeApply applies ops, each a list of plan operations, as one
// plan through Run, with a fixed id source (new row and column ids are
// fresh: with the real source two runs differ), writing dst (in place
// when dst is src).
func lawShapeApply(src, dst string, opsIn []laws.Op) error {
	var flat []map[string]any
	for _, o := range opsIn {
		flat = append(flat, o.([]map[string]any)...)
	}
	b, err := json.Marshal(map[string]any{"ops": flat})
	if err != nil {
		return err
	}
	opt := Options{IDs: ids.Fixed(7, time.Date(2000, 1, 1, 0, 0, 0, 0, time.UTC))}
	if dst != src {
		opt.Out = dst
	}
	_, err = Run(src, b, opt)
	return err
}

// anchorsOf lists the cells of g spanning more than one line along l:
// (along, across, span along, span across).
func anchorsOf(g gridShape, l edit.Line) [][4]int {
	var out [][4]int
	for r, row := range g.cells {
		for c, cell := range row {
			if cell.merged {
				continue
			}
			a := [4]int{r, c, cell.rs, cell.cs}
			if l == edit.Columns {
				a = [4]int{c, r, cell.cs, cell.rs}
			}
			if a[2] > 1 {
				out = append(out, a)
			}
		}
	}
	return out
}

// cellAt returns a pointer to the cell along/across l.
func cellAt(g *gridShape, l edit.Line, along, across int) *gridCell {
	if l == edit.Columns {
		return &g.cells[across][along]
	}
	return &g.cells[along][across]
}

// setSpan sets a cell's span along l.
func setSpan(c *gridCell, l edit.Line, v int) {
	if l == edit.Columns {
		c.cs = v
	} else {
		c.rs = v
	}
}

// expectInsert is the oracle of an insert of k lines along l at the
// boundary before line p (0-based), copying line at's size.
func expectInsert(cur gridShape, l edit.Line, at, p, k int) gridShape {
	g := cloneShape(cur)
	crossed := map[int]bool{}
	for _, a := range anchorsOf(cur, l) {
		if a[0] < p && p < a[0]+a[2] {
			setSpan(cellAt(&g, l, a[0], a[1]), l, a[2]+k)
			for o := a[1]; o < a[1]+a[3]; o++ {
				crossed[o] = true
			}
		}
	}
	newCell := func(across int) gridCell {
		if crossed[across] {
			return gridCell{merged: true}
		}
		return gridCell{text: "E", cs: 1, rs: 1}
	}
	if l == edit.Rows {
		size := g.rows[at]
		var rows [][]gridCell
		for range k {
			var r []gridCell
			for c := range g.cols {
				r = append(r, newCell(c))
			}
			rows = append(rows, r)
		}
		g.cells = slices.Insert(g.cells, p, rows...)
		g.rows = slices.Insert(g.rows, p, slices.Repeat([]float64{size}, k)...)
		g.h += size * float64(k)
	} else {
		size := g.cols[at]
		for r := range g.cells {
			var add []gridCell
			for range k {
				add = append(add, newCell(r))
			}
			g.cells[r] = slices.Insert(g.cells[r], p, add...)
		}
		g.cols = slices.Insert(g.cols, p, slices.Repeat([]float64{size}, k)...)
		g.w += size * float64(k)
	}
	return g
}

// expectDelete is the oracle of a delete of lines [lo, lo+k) along l,
// and whether the contract refuses it (an anchor deleted while its
// region reaches past the deleted lines).
func expectDelete(cur gridShape, l edit.Line, lo, k int) (gridShape, bool) {
	g := cloneShape(cur)
	hi := lo + k
	for _, a := range anchorsOf(cur, l) {
		switch {
		case a[0] >= lo && a[0] < hi && a[0]+a[2] > hi:
			return g, false
		case a[0] < lo && a[0]+a[2] > lo:
			setSpan(cellAt(&g, l, a[0], a[1]), l, a[2]-(min(a[0]+a[2], hi)-lo))
		}
	}
	if l == edit.Rows {
		for _, h := range g.rows[lo:hi] {
			g.h -= h
		}
		g.cells = slices.Delete(g.cells, lo, hi)
		g.rows = slices.Delete(g.rows, lo, hi)
		g.h = atLeastGrid(g.h, g.rows)
	} else {
		for _, w := range g.cols[lo:hi] {
			g.w -= w
		}
		for r := range g.cells {
			g.cells[r] = slices.Delete(g.cells[r], lo, hi)
		}
		g.cols = slices.Delete(g.cols, lo, hi)
		g.w = atLeastGrid(g.w, g.cols)
	}
	return g, true
}

// atLeastGrid is the contract's frame size after a delete, given the
// frame shrunk by the deleted lines (v, in pt) and the remaining lines:
// a frame that was smaller than the deleted lines takes the remaining
// lines' size. The tolerance absorbs read's rounding to 0.01 pt.
func atLeastGrid(v float64, rest []float64) float64 {
	if v >= -0.005 {
		return v
	}
	sum := 0.0
	for _, x := range rest {
		sum += x
	}
	return sum
}

// cloneShape deep-copies a shape without its operations.
func cloneShape(s gridShape) gridShape {
	g := gridShape{w: s.w, h: s.h, cols: slices.Clone(s.cols), rows: slices.Clone(s.rows)}
	for _, r := range s.cells {
		g.cells = append(g.cells, slices.Clone(r))
	}
	return g
}

// varyShape picks one row or column operation on the table and returns
// the shape the oracle expects with the operation attached. Deletes the
// contract refuses are not picked; an insert is always possible.
func varyShape(rng *rand.Rand, t laws.Target, cur gridShape) gridShape {
	for range 16 {
		l := edit.Rows
		if rng.IntN(2) == 1 {
			l = edit.Columns
		}
		n := len(cur.rows)
		if l == edit.Columns {
			n = len(cur.cols)
		}
		at := rng.IntN(n)
		k := 1 + rng.IntN(2)
		addr := t.Addr + "/" + l.String() + ":" + strconv.Itoa(at+1)
		if rng.IntN(2) == 0 && n > k && at+k <= n {
			g, ok := expectDelete(cur, l, at, k)
			if !ok {
				continue
			}
			g.ops = []map[string]any{{"op": l.String() + ".delete", "at": addr, "count": k}}
			return g
		}
		p, pos := at, "before"
		if rng.IntN(2) == 0 {
			p, pos = at+1, "after"
		}
		g := expectInsert(cur, l, at, p, k)
		g.ops = []map[string]any{{"op": l.String() + ".insert", "at": addr, "position": pos, "count": k}}
		return g
	}
	g := expectInsert(cur, edit.Rows, 0, 1, 1)
	g.ops = []map[string]any{{"op": "row.insert", "at": t.Addr + "/row:1", "position": "after"}}
	return g
}

// shapeSuite is the table shape suite.
func shapeSuite() *laws.Suite[gridShape] {
	return &laws.Suite[gridShape]{
		Name:  "table shape",
		Read:  lawTables,
		Show:  showShape,
		Set:   func(_ laws.Target, v gridShape) laws.Op { return v.ops },
		Vary:  varyShape,
		Apply: lawShapeApply,
		// Every operation Vary picks is one the contract accepts.
		Refused: func(error) bool { return false },
		Units:   edit.Units(),
		Owns:    lawOwnsFrame,
		Fail: func() laws.Op {
			return []map[string]any{{"op": "row.insert", "at": "slide1/s999999/row:1", "position": "after"}}
		},
		Undo: func(rng *rand.Rand, t laws.Target) (laws.Op, laws.Op) {
			if rng.IntN(2) == 0 {
				return []map[string]any{{"op": "column.insert", "at": t.Addr + "/column:1", "position": "before", "count": 2}},
					[]map[string]any{{"op": "column.delete", "at": t.Addr + "/column:1", "count": 2}}
			}
			return []map[string]any{{"op": "row.insert", "at": t.Addr + "/row:1", "position": "before"}},
				[]map[string]any{{"op": "row.delete", "at": t.Addr + "/row:1"}}
		},
		Budget: 6,
	}
}

// twoTablesSlide is a slide with the merged fixture's table s3 and a
// plain 2 by 3 table s4, so that sequencing has two targets.
func twoTablesSlide() []byte {
	merged := string(pptxtest.MergedTableSlide())
	i := strings.Index(merged, "<p:graphicFrame>")
	j := strings.LastIndex(merged, "</p:graphicFrame>") + len("</p:graphicFrame>")
	var b strings.Builder
	b.WriteString(pptxtest.TblPr + pptxtest.Grid(3))
	for r := 1; r <= 2; r++ {
		b.WriteString(`<a:tr h="370840">`)
		for c := 1; c <= 3; c++ {
			b.WriteString(pptxtest.Cell("", pptxtest.CellText(r, c)))
		}
		b.WriteString(`</a:tr>`)
	}
	return pptxtest.Slide(pptxtest.Shape(2, "Title"), merged[i:j], pptxtest.TableFrame(4, b.String()))
}

// TestLawsTableShape runs the shape suite on the merged fixture, the
// block merge fixtures, a two-table slide and a plain table, requiring
// every law to run on each.
func TestLawsTableShape(t *testing.T) {
	for i, slide := range [][]byte{pptxtest.MergedTableSlide(), blockSlide(), twoTablesSlide(), pptxtest.TableSlide(3, 4), repeatedSpans()} {
		for seed := range uint64(10) {
			var rep laws.Report
			shapeSuite().Check(t, pptxtest.Deck(t, slide), 60+10*uint64(i)+seed, &rep)
			if rep.IdentityPlans != 1 || rep.InverseOK == 0 || rep.AtomicPlans == 0 || rep.UndoPlans == 0 || rep.InverseRefused != 0 {
				t.Errorf("fixture %d seed %d: %s", i, seed, rep.String())
			}
			if i == 2 && rep.SequencePairs == 0 {
				t.Errorf("fixture %d seed %d: no sequence pair: %s", i, seed, rep.String())
			}
			t.Logf("fixture %d seed %d: %s", i, seed, rep.String())
		}
	}
}

// shapeCounts tallies the corpus table shape pass.
type shapeCounts struct {
	decks, tables int
	applied       map[string]int // by operation
	refused       map[string]int // by operation and reason
	rep           laws.Report
}

// add sums o into c.
func (c *shapeCounts) add(o shapeCounts) {
	c.decks += o.decks
	c.tables += o.tables
	for _, m := range []struct{ dst, src *map[string]int }{{&c.applied, &o.applied}, {&c.refused, &o.refused}} {
		if *m.dst == nil {
			*m.dst = map[string]int{}
		}
		for k, v := range *m.src {
			(*m.dst)[k] += v
		}
	}
	c.rep.Add(o.rep)
}

// TestTableShapeCorpus runs, on every table of every PPTX_CORPUS deck
// read shows a grid for (one subtest per deck): a row inserted after row
// 1 and a column inserted after column 1, each read back against the
// oracle, saved through the commit's write-set check and re-read whole;
// each with the delete of what it inserted, in one plan, which must
// write nothing; and row 1 and column 1 deleted, read back against the
// oracle or refused by the reason the oracle predicts. Then the shape
// laws on the deck. It logs applied and refused counts by reason.
func TestTableShapeCorpus(t *testing.T) {
	files := corpustest.Files(testdeck.Corpus(t), os.Getenv("PPTX_CORPUS"))
	t.Parallel()
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, c *shapeCounts) {
		vals, err := lawTables(f.Path)
		if err != nil || len(vals) == 0 {
			return
		}
		c.decks++
		c.tables += len(vals)
		c.applied, c.refused = map[string]int{}, map[string]int{}
		path := laws.Private(t, f.Path)
		for _, v := range vals {
			at := v.Target.Addr
			type step struct {
				name string
				ops  []map[string]any
				want gridShape
				ok   bool
			}
			ins := func(l edit.Line) step {
				return step{l.String() + ".insert", []map[string]any{{"op": l.String() + ".insert", "at": at + "/" + l.String() + ":1", "position": "after"}}, expectInsert(v.V, l, 0, 1, 1), true}
			}
			del := func(l edit.Line) step {
				n := len(v.V.rows)
				if l == edit.Columns {
					n = len(v.V.cols)
				}
				g, ok := expectDelete(v.V, l, 0, 1)
				return step{l.String() + ".delete", []map[string]any{{"op": l.String() + ".delete", "at": at + "/" + l.String() + ":1"}}, g, ok && n > 1}
			}
			for _, s := range []step{ins(edit.Rows), ins(edit.Columns), del(edit.Rows), del(edit.Columns)} {
				dst := filepath.Join(t.TempDir(), "out.pptx")
				err := lawShapeApply(path, dst, []laws.Op{s.ops})
				if err != nil {
					var ce *cli.Error
					reason := "error"
					if lawRefusal(err, &ce) {
						reason = ce.Code + ": " + refusalKind(ce.Message)
					}
					c.refused[s.name+" "+reason]++
					if s.ok {
						t.Errorf("%s %s: %v", at, s.name, err)
					}
					continue
				}
				if !s.ok {
					t.Errorf("%s %s: applied, the oracle expected a refusal", at, s.name)
					continue
				}
				c.applied[s.name]++
				after, err := lawTables(dst)
				if err != nil {
					t.Fatal(err)
				}
				got, ok := findShape(after, v.Target)
				switch {
				case !ok:
					t.Errorf("%s %s: the table no longer reads", at, s.name)
				case showShape(got) != showShape(s.want):
					t.Errorf("%s %s:\n got %s\nwant %s", at, s.name, showShape(got), showShape(s.want))
				}
				if err := laws.Untargeted(path, dst, v.Target.Part, edit.Units(), func(e *tree.Node) bool { return lawOwnsFrame(v.Target, e) }); err != nil {
					t.Errorf("%s %s: %v", at, s.name, err)
				}
			}
			for _, pair := range [][]map[string]any{
				{{"op": "row.insert", "at": at + "/row:1", "position": "after"}, {"op": "row.delete", "at": at + "/row:2"}},
				{{"op": "column.insert", "at": at + "/column:1", "position": "after"}, {"op": "column.delete", "at": at + "/column:2"}},
			} {
				before, err := os.ReadFile(path) //nolint:gosec // G304: the test's private copy
				if err != nil {
					t.Fatal(err)
				}
				if err := lawShapeApply(path, path, []laws.Op{pair}); err != nil {
					t.Errorf("%s undo pair %v: %v", at, pair[0]["op"], err)
					continue
				}
				if after, _ := os.ReadFile(path); string(after) != string(before) { //nolint:gosec // G304: the test's private copy
					t.Errorf("%s undo pair %v wrote the deck", at, pair[0]["op"])
				}
				c.applied[fmt.Sprint(pair[0]["op"])+" undo pair"]++
			}
		}
		s := shapeSuite()
		s.Budget = 2
		s.Check(t, f.Path, uint64(f.Index), &c.rep)
	})
	var sum shapeCounts
	for _, r := range res {
		sum.add(r.Value)
	}
	b, _ := json.Marshal(map[string]any{"applied": sum.applied, "refused": sum.refused})
	t.Logf("decks with tables %d, tables %d; %s; laws: %s", sum.decks, sum.tables, b, sum.rep.String())
	if sum.decks == 0 && !corpustest.Sharded() {
		t.Error("no corpus deck has a table")
	}
}

// lawRefusal reports whether err is a *cli.Error (or the first of a
// cli.Errors), setting ce.
func lawRefusal(err error, ce **cli.Error) bool {
	var many cli.Errors
	switch {
	case errors.As(err, ce):
		return true
	case errors.As(err, &many) && len(many) > 0:
		*ce = many[0]
		return true
	}
	return false
}

// refusalKind names a refusal by the start of its message, up to the
// first colon after the edit layer's prefix.
func refusalKind(msg string) string {
	msg = strings.TrimPrefix(msg, "edit: ")
	if i := strings.Index(msg, ":"); i >= 0 {
		return msg[:i]
	}
	return msg
}

// findShape returns the shape of target t among vals.
func findShape(vals []laws.Value[gridShape], t laws.Target) (gridShape, bool) {
	for _, v := range vals {
		if v.Target == t {
			return v.V, true
		}
	}
	return gridShape{}, false
}
