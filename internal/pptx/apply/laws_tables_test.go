package apply

import (
	"encoding/json"
	"errors"
	"fmt"
	"math/rand/v2"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// lawCells returns every table cell of the deck at path that shows html
// (not merged away, with a text body), slide by slide in paint order,
// each addressed as slide3/s17/row:R/cell:C with its html as read shows
// it. A slide that cannot be read is skipped.
func lawCells(path string) ([]laws.Value[string], error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return nil, err
	}
	var out []laws.Value[string]
	for _, part := range d.Slides {
		s, err := d.ReadSlide(part)
		if err != nil {
			continue
		}
		for _, o := range s.Objects {
			if o.Table == nil {
				continue
			}
			for r, row := range o.Table.Cells {
				for c, cell := range row {
					if cell.Merged || !cell.HasText {
						continue
					}
					addr := s.Name + "/" + o.ID + "/row:" + strconv.Itoa(r+1) + "/cell:" + strconv.Itoa(c+1)
					out = append(out, laws.Value[string]{Target: laws.Target{Part: part, Addr: addr}, V: cell.HTML})
				}
			}
		}
	}
	return out, nil
}

// lawTextSet is the text.set operation of a plan, as JSON.
func lawTextSet(at, html string) laws.Op {
	return map[string]any{"op": "text.set", "at": at, "html": html}
}

// lawPlanApply applies ops (plan operations as JSON values) as one plan
// through Run, writing dst (in place when dst is src).
func lawPlanApply(src, dst string, opsIn []laws.Op) error {
	b, err := json.Marshal(map[string]any{"ops": opsIn})
	if err != nil {
		return err
	}
	opt := Options{}
	if dst != src {
		opt.Out = dst
	}
	_, err = Run(src, b, opt)
	return err
}

// lawCellRefused reports whether err is a documented refusal of a cell
// write: operation_failed (the text the grammar cannot store so that it
// reads back). Any other code fails the law.
func lawCellRefused(err error) bool {
	var ce *cli.Error
	return errors.As(err, &ce) && ce.Code == cli.CodeOperationFailed
}

// lawOwnsFrame reports whether unit e is the table frame a cell target
// names (slide3/s17~2/row:R/cell:C: the second object with cNvPr id 17
// in document order), the unit whose own bytes a cell write changes.
func lawOwnsFrame(t laws.Target, e *tree.Node) bool {
	if !derive.Is(e, derive.PML, "graphicFrame") {
		return false
	}
	_, rest, _ := strings.Cut(t.Addr, "/")
	id, _, _ := strings.Cut(rest, "/")
	raw, n, dup := strings.Cut(strings.TrimPrefix(id, "s"), "~")
	ord := 1
	if dup {
		ord, _ = strconv.Atoi(n)
	}
	root := e
	for root.Parent() != nil {
		root = root.Parent()
	}
	seen := 0
	owns := false
	root.Walk(func(n *tree.Node) bool {
		if seen >= ord || n.Kind() != tree.ElementNode {
			return seen < ord
		}
		if c := derive.Child(nvOf(n), derive.PML, "cNvPr"); c != nil {
			if v, _ := c.Attr("id"); v == raw {
				seen++
				owns = seen == ord && n == e
			}
		}
		return seen < ord
	})
	return owns
}

// nvOf returns the non-visual properties child of an object element
// (p:nvSpPr, p:nvGraphicFramePr, ...), or nil.
func nvOf(e *tree.Node) *tree.Node {
	for c := range e.ElementsSeq() {
		if derive.In(c, derive.PML) && strings.HasPrefix(c.Local(), "nv") && strings.HasSuffix(c.Local(), "Pr") {
			return c
		}
	}
	return nil
}

// cellsSuite is the table cell text suite: text.set at every cell read
// shows html for, its value the html, varied by a paragraph of new text
// added after the cell's own.
func cellsSuite() *laws.Suite[string] {
	return &laws.Suite[string]{
		Name: "table cells",
		Read: lawCells,
		Show: func(v string) string { return v },
		Set:  func(t laws.Target, v string) laws.Op { return lawTextSet(t.Addr, v) },
		// A paragraph is added after the cell's own, so that its links
		// (and their relationships) stay.
		Vary: func(rng *rand.Rand, _ laws.Target, cur string) string {
			return cur + fmt.Sprintf("<p>law %d</p>", rng.IntN(10000))
		},
		Apply:   lawPlanApply,
		Refused: lawCellRefused,
		Units:   edit.Units(),
		Owns:    lawOwnsFrame,
		Fail:    func() laws.Op { return lawTextSet("slide1/s999999/row:1/cell:1", "<p>x</p>") },
		Budget:  4,
	}
}

// TestLawsTableCells runs the cell suite on the merged fixture and on a
// plain 3 by 4 table: identity, read after write, untargeted bytes,
// atomicity and sequencing. It requires read-backs on both.
func TestLawsTableCells(t *testing.T) {
	for i, slide := range [][]byte{pptxtest.MergedTableSlide(), pptxtest.TableSlide(3, 4)} {
		var rep laws.Report
		cellsSuite().Check(t, pptxtest.Deck(t, slide), uint64(40+i), &rep)
		if rep.IdentityPlans != 1 || rep.InverseOK == 0 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 {
			t.Errorf("fixture %d: %s", i, rep.String())
		}
		t.Logf("fixture %d: %s", i, rep.String())
	}
}

// tableCounts is what the corpus cell suite exercised on one deck.
type tableCounts struct {
	decks, tables, cells  int
	firstOK, firstRefused int
	rep                   laws.Report
}

// firstCells returns the first cell read shows html for of each table,
// in deck order.
func firstCells(vals []laws.Value[string]) []laws.Value[string] {
	var out []laws.Value[string]
	seen := map[string]bool{}
	for _, v := range vals {
		table := v.Target.Addr[:strings.Index(v.Target.Addr, "/row:")]
		if !seen[table] {
			seen[table] = true
			out = append(out, v)
		}
	}
	return out
}

// TestLawsTableCellsCorpus runs the cell suite on every corpus deck with
// a table cell that shows html (PPTX_CORPUS), one subtest per deck:
// identity (every cell's html sent back is a no-op), read after write,
// untargeted bytes, atomicity and sequencing; then text.set of new text
// on the first such cell of each table, which must read back.
func TestLawsTableCellsCorpus(t *testing.T) {
	files := corpustest.Files(testdeck.Corpus(t), os.Getenv("PPTX_CORPUS"))
	t.Parallel()
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, c *tableCounts) {
		vals, err := lawCells(f.Path)
		if err != nil || len(vals) == 0 {
			return
		}
		c.decks++
		c.cells += len(vals)
		firsts := firstCells(vals)
		c.tables += len(firsts)
		s := cellsSuite()
		s.Budget = 2
		s.Check(t, f.Path, uint64(f.Index), &c.rep)
		path := laws.Private(t, f.Path)
		for k, v := range firsts {
			want := "<p>first cell " + strconv.Itoa(k) + "</p>"
			dst := filepath.Join(t.TempDir(), "first.pptx")
			err := lawPlanApply(path, dst, []laws.Op{lawTextSet(v.Target.Addr, want)})
			switch {
			case err != nil && lawCellRefused(err):
				c.firstRefused++
				t.Logf("%s: refused: %v", v.Target.Addr, err)
				continue
			case err != nil:
				t.Errorf("%s: %v", v.Target.Addr, err)
				continue
			}
			after, err := lawCells(dst)
			if err != nil {
				t.Fatal(err)
			}
			found := false
			for _, a := range after {
				if a.Target == v.Target {
					found = a.V == want
				}
			}
			if !found {
				t.Errorf("%s: %s does not read back", v.Target.Addr, want)
				continue
			}
			c.firstOK++
		}
	})
	var sum tableCounts
	for _, r := range res {
		sum.decks += r.Value.decks
		sum.tables += r.Value.tables
		sum.cells += r.Value.cells
		sum.firstOK += r.Value.firstOK
		sum.firstRefused += r.Value.firstRefused
		sum.rep.Add(r.Value.rep)
	}
	t.Logf("decks with table cells %d, tables %d, cells %d; first cell set %d read back, %d refused; %s",
		sum.decks, sum.tables, sum.cells, sum.firstOK, sum.firstRefused, sum.rep.String())
	if sum.decks == 0 && !corpustest.Sharded() {
		t.Error("no corpus deck has a table cell")
	}
}
