package apply

import (
	"fmt"
	"math/rand/v2"
	"os"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// lawCommentParts returns, for each worksheet of the workbook at path,
// the part of its comments ("" for none) by sheet name.
func lawCommentParts(path string) (map[string]string, error) {
	data, err := os.ReadFile(path) //nolint:gosec // test input
	if err != nil {
		return nil, err
	}
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		return nil, err
	}
	defer pkg.Close() //nolint:errcheck // an in-memory package holds nothing to release
	w, err := edit.New(pkg)
	if err != nil {
		return nil, err
	}
	out := map[string]string{}
	for _, r := range w.Sheets() {
		if r.Part == "" {
			continue
		}
		rels, err := pkg.Rels(r.Part)
		if err != nil {
			continue
		}
		for _, rel := range rels.All() {
			if ctypes.Is(rel.Type, ctypes.RelComments) && !rel.External() {
				if p, err := rels.TargetPart(rel); err == nil {
					out[r.Name] = p
				}
			}
		}
	}
	return out, nil
}

// commentsSuite is the comments suite: comment.set on every legacy
// comment read shows (its value the text), varied by a new text; its
// part is the comments part, the only part a text change writes. Its
// undo pair adds a comment on the target's sheet at the grid's last
// cell (when that has none) and deletes it, which writes nothing.
func commentsSuite() *laws.Suite[string] {
	return &laws.Suite[string]{
		Name: "comments",
		Read: func(path string) ([]laws.Value[string], error) {
			data, err := os.ReadFile(path) //nolint:gosec // test input
			if err != nil {
				return nil, err
			}
			c, err := read.Comments(data, "", read.Options{})
			if err != nil {
				return nil, err
			}
			parts, err := lawCommentParts(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[string]
			for _, e := range c.Comments {
				a := ops.AtCell(e.At)
				if e.Threaded || parts[a.Sheet] == "" {
					continue
				}
				out = append(out, laws.Value[string]{Target: laws.Target{Part: parts[a.Sheet], Addr: e.At}, V: e.Text})
			}
			return out, nil
		},
		Show: func(v string) string { return fmt.Sprintf("%q", v) },
		Set: func(t laws.Target, v string) laws.Op {
			return &ops.CommentSet{At: ops.AtCell(t.Addr), Text: v}
		},
		Vary: func(rng *rand.Rand, _ laws.Target, cur string) string {
			v := fmt.Sprintf("law %d\nline & <b>", rng.IntN(10000))
			if v == cur {
				v += "+"
			}
			return v
		},
		Undo: func(_ *rand.Rand, t laws.Target) (laws.Op, laws.Op) {
			at := ops.AtCell(model.Cell(ops.AtCell(t.Addr).Sheet, 1048576, 16384))
			return &ops.CommentAdd{At: at, Text: "law undo", Author: "Law"}, &ops.CommentDelete{At: at}
		},
		Apply:   lawApplyXlsx,
		Refused: func(error) bool { return false },
		Units:   edit.Units{},
		Owns:    func(laws.Target, *tree.Node) bool { return true },
		Fail: func() laws.Op {
			return &ops.CommentSet{At: ops.AtCell("'dd no such sheet'!A1"), Text: "x"}
		},
		Budget: 4,
	}
}

// TestLawsComments runs the comments suite on the comments fixture:
// every law, with varied texts read back, undo pairs and sequence
// pairs.
func TestLawsComments(t *testing.T) {
	xlsxtest.Skip(t, func() {
		var rep laws.Report
		p, err := cmBook().Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		commentsSuite().Check(t, p, 51, &rep)
		if rep.InverseOK < 3 || rep.IdentityPlans != 1 || rep.AtomicPlans == 0 || rep.SequencePairs == 0 || rep.UndoPlans < 3 {
			t.Errorf("laws exercised too little: %s", rep.String())
		}
		t.Log(rep.String())
	})
}
