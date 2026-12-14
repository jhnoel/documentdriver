package apply

import (
	"errors"
	"math/rand/v2"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/vsdx/integrity"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// dupValue is the duplicate suite's value: the number of objects in
// the target's container as read shows them (Show), and, for a value
// to set, whether to copy the target (object.duplicate) and by how
// much. A value with dup false sets nothing (a zero object.move), so
// the identity law's plan of every target as read writes nothing.
type dupValue struct {
	count  int
	dup    bool
	dx, dy float64
}

// dupUnits divides a page part for the duplicate suite: the Shape
// elements whose ID the source drawing's pages already hold (at most
// maxID), the Shapes element of the page and of each such shape, and
// the Connects element. A copy's shapes (IDs above maxID) and Connect
// rows are not units, so the unit lists of the source and the output
// pair up, and the copy shows in the own bytes of the Shapes that
// holds it (and the copied rows in the Connects).
type dupUnits struct{ maxID uint32 }

var _ plan.Units = dupUnits{}

// HasUnits implements plan.Units: page and master contents parts.
func (dupUnits) HasUnits(d *tree.Document) bool { return glueUnits{}.HasUnits(d) }

// IsUnit implements plan.Units for dupUnits.
func (u dupUnits) IsUnit(e *tree.Node) bool {
	if e == nil || e.Kind() != tree.ElementNode || !vsd.IsMain(e.Space()) {
		return false
	}
	switch e.Local() {
	case vsd.ElemShape:
		return u.oldShape(e)
	case vsd.ElemShapes:
		p := e.Parent()
		return p != nil && p.Kind() == tree.ElementNode && (p.Local() == vsd.ElemPageContents || p.Local() == vsd.ElemMasterContents || (p.Local() == vsd.ElemShape && u.oldShape(p)))
	case vsd.ElemConnects:
		return true
	}
	return false
}

// oldShape reports whether Shape element e has an ID the source
// drawing held (at most maxID).
func (u dupUnits) oldShape(e *tree.Node) bool {
	raw, _ := e.Attr("ID")
	id, err := strconv.ParseUint(raw, 10, 32)
	return err == nil && uint32(id) <= u.maxID
}

// Describe implements plan.Units for dupUnits.
func (dupUnits) Describe(e *tree.Node) string { return glueUnits{}.Describe(e) }

// dupOwns reports whether unit e belongs to a duplicate of target t:
// the Shapes element holding t (the copy is inserted there) and the
// Connects element (glue inside a copied group is copied there).
func dupOwns(t laws.Target, e *tree.Node) bool {
	if e == nil || e.Kind() != tree.ElementNode {
		return false
	}
	if e.Local() == vsd.ElemConnects {
		return true
	}
	if e.Local() != vsd.ElemShapes {
		return false
	}
	for c := range e.ElementsSeq() {
		if lawOwnsShape(t, c) {
			return true
		}
	}
	return false
}

// duplicateSuite is the object.duplicate suite for the drawing at src:
// every object of the pages whose largest shape ID is the drawing's
// largest (so a copy's new IDs are above every ID the source holds,
// which dupUnits needs), its value the size of its container, varied
// by duplicating it with a random offset, undone by deleting the
// copy through its alias in the same plan. A plan refused with
// invalid_output is a documented refusal when the source already has
// a finding of the kind it names (a copy does not carry its source's
// defects; docs/contract.md section 3, object.duplicate).
func duplicateSuite(t *testing.T, src string) *laws.Suite[dupValue] {
	t.Helper()
	pages, err := lawPages(src)
	if err != nil {
		t.Fatalf("duplicate suite: %v", err)
	}
	var maxID uint32
	pageMax := map[string]uint32{}
	for _, lp := range pages {
		for _, o := range lp.page.Objects {
			if id := lawShapeIDOf(o.ID); id > pageMax[lp.page.ID] {
				pageMax[lp.page.ID] = id
			}
		}
		maxID = max(maxID, pageMax[lp.page.ID])
	}
	kinds := map[string]bool{}
	if pkg, err := opc.Open(src); err == nil {
		if findings, err := integrity.Check(pkg); err == nil {
			for _, f := range findings {
				kinds[f.Kind] = true
			}
		}
		if err := pkg.Close(); err != nil {
			t.Fatalf("close %s: %v", src, err)
		}
	}
	return &laws.Suite[dupValue]{
		Name: "duplicate",
		Read: func(path string) ([]laws.Value[dupValue], error) {
			pages, err := lawPages(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[dupValue]
			for _, lp := range pages {
				if pageMax[lp.page.ID] != maxID || maxID == 0 {
					continue
				}
				count := map[string]int{}
				for _, o := range lp.page.Objects {
					count[o.Parent]++
				}
				for _, o := range lp.page.Objects {
					out = append(out, laws.Value[dupValue]{Target: laws.Target{Part: lp.part, Addr: o.ID}, V: dupValue{count: count[o.Parent]}})
				}
			}
			return out, nil
		},
		Show: func(v dupValue) string { return strconv.Itoa(v.count) },
		Set: func(t laws.Target, v dupValue) laws.Op {
			if !v.dup {
				return &ops.ObjectMoveSpec{At: t.Addr}
			}
			return &ops.ObjectDuplicateSpec{At: t.Addr, DX: v.dx, DY: v.dy}
		},
		Vary: func(rng *rand.Rand, _ laws.Target, cur dupValue) dupValue {
			return dupValue{count: cur.count + 1, dup: true, dx: float64(9 * rng.IntN(4)), dy: float64(9 * rng.IntN(4))}
		},
		Apply: lawApply,
		Refused: func(err error) bool {
			var ce *cli.Error
			if !errors.As(err, &ce) {
				return false
			}
			if ce.Code == cli.CodeInvalidOutput {
				kind, _, _ := strings.Cut(ce.Detail, " ")
				return kinds[kind]
			}
			return lawRefused(err)
		},
		Units: dupUnits{maxID: maxID},
		Owns:  dupOwns,
		Fail:  lawFail,
		Undo: func(rng *rand.Rand, t laws.Target) (laws.Op, laws.Op) {
			return &ops.ObjectDuplicateSpec{At: t.Addr, As: "lawcopy", DX: float64(9 * (1 + rng.IntN(3)))}, &ops.ObjectDeleteSpec{At: "$lawcopy"}
		},
		Budget: 4,
	}
}
