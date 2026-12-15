package apply

import (
	"errors"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
)

// dupCorpusCounts are one corpus file's object.duplicate tally.
type dupCorpusCounts struct {
	tried, ok, refused, gated, failed int
	refusals                          map[string]int
}

// dupCorpusOffset is the offset each corpus copy is moved by, in
// points.
const dupCorpusOffset = 18.0

// TestDuplicateCorpus duplicates the first and the last top-level
// object of the first page of every VSDX_CORPUS drawing, each in its
// own plan moved by 18 pt, and counts the outcomes: ok (the output
// passes the integrity gate and read shows the copy right after the
// original in paint order, with the original's kind, name, master and
// text, its box the original's moved by the offset, and the original
// unchanged), refused (operation_failed, a documented refusal, named),
// gated (invalid_output whose finding's kind the input already has:
// a copied defect) and failed (anything else, which fails the test).
// Visio is not available: that Visio opens the copies is not checked
// here. It skips without VSDX_CORPUS.
func TestDuplicateCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *dupCorpusCounts) {
		r.refusals = map[string]int{}
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		sum, err := read.Document(input, "BASE")
		if err != nil || len(sum.Pages) == 0 {
			return
		}
		page, err := read.PageModel(input, sum.Pages[0].ID, read.Options{Detail: "full"})
		if err != nil {
			return
		}
		var top []*model.Object
		for _, o := range page.Objects {
			if o.Parent == "" {
				top = append(top, o)
			}
		}
		if len(top) == 0 {
			return
		}
		targets := []*model.Object{top[0]}
		if len(top) > 1 {
			targets = append(targets, top[len(top)-1])
		}
		inKinds := map[string]bool{}
		if findings, err := inputFindings(input); err == nil {
			for _, k := range findings {
				inKinds[k] = true
			}
		}
		for _, o := range targets {
			r.tried++
			out := filepath.Join(t.TempDir(), "out"+filepath.Ext(f.Path))
			p := &ops.Plan{Ops: []ops.Spec{&ops.ObjectDuplicateSpec{At: o.ID, As: "c", DX: dupCorpusOffset, DY: dupCorpusOffset}}}
			result, err := Run(f.Path, p, Options{Out: out})
			var ce *cli.Error
			switch {
			case err == nil:
			case errors.As(err, &ce) && ce.Code == cli.CodeOperationFailed:
				r.refused++
				r.refusals[refusalKind(ce.Message)]++
				continue
			case errors.As(err, &ce) && ce.Code == cli.CodeInvalidOutput && inKinds[firstWord(ce.Detail)]:
				r.gated++
				r.refusals["gate: "+firstWord(ce.Detail)]++
				continue
			default:
				r.failed++
				detail := ""
				if ce != nil {
					detail = ce.Detail
				}
				t.Errorf("%s: duplicate %s: %v (detail %q)", f.Name, o.ID, err, detail)
				continue
			}
			if msg := checkCorpusCopy(input, out, sum.Pages[0].ID, o, result.Aliases["c"]); msg != "" {
				r.failed++
				t.Errorf("%s: duplicate %s: %s", f.Name, o.ID, msg)
				continue
			}
			r.ok++
		}
	}, corpustest.MaxParallel(2))
	var tried, ok, refused, gated, failed int
	refusals := map[string]int{}
	for _, r := range res {
		if !r.Ran {
			continue
		}
		tried += r.Value.tried
		ok += r.Value.ok
		refused += r.Value.refused
		gated += r.Value.gated
		failed += r.Value.failed
		for k, n := range r.Value.refusals {
			refusals[k] += n
		}
	}
	t.Logf("vsdx object.duplicate corpus: %d files, %d tried: ok %d, refused %d, gated %d, failed %d; refusals %v", len(res), tried, ok, refused, gated, failed, refusals)
	if !corpustest.Sharded() && ok == 0 {
		t.Error("no corpus duplicate succeeded")
	}
}

// inputFindings returns the integrity finding kinds of the drawing
// bytes input.
func inputFindings(input []byte) ([]string, error) {
	_, findings, err := inputFacts(input)
	if err != nil {
		return nil, err
	}
	var out []string
	for _, f := range findings {
		out = append(out, f.Kind)
	}
	return out, nil
}

// firstWord returns s up to its first space.
func firstWord(s string) string {
	w, _, _ := strings.Cut(s, " ")
	return w
}

// refusalKind returns the reason part of a refusal message, without
// the addresses that differ from file to file.
func refusalKind(msg string) string {
	if _, rest, ok := strings.Cut(msg, ": "); ok {
		msg = rest
	}
	if i := strings.LastIndex(msg, ": "); i >= 0 && strings.Contains(msg[:i], "vsdx edit") {
		msg = msg[:i]
	}
	if len(msg) > 90 {
		msg = msg[:90]
	}
	return msg
}

// checkCorpusCopy checks one corpus copy: the output page (pageID of
// out) shows copy right after o in paint order, with o's kind, name,
// master and text, its box o's moved by dupCorpusOffset in x and y
// (when o shows one), the original as the input showed it, and as
// many objects as the input plus the copied ones. It returns "" when
// all hold, else what failed.
func checkCorpusCopy(input []byte, out, pageID string, o *model.Object, copyAddr string) string {
	data, err := os.ReadFile(out)
	if err != nil {
		return err.Error()
	}
	pg, err := read.PageModel(data, pageID, read.Options{Detail: "full"})
	if err != nil {
		return "reading the output: " + err.Error()
	}
	before, err := read.PageModel(input, pageID, read.Options{Detail: "full"})
	if err != nil {
		return err.Error()
	}
	byID := map[string]*model.Object{}
	var topOrder []string
	for _, x := range pg.Objects {
		byID[x.ID] = x
		if x.Parent == "" {
			topOrder = append(topOrder, x.ID)
		}
	}
	c, orig := byID[copyAddr], byID[o.ID]
	if c == nil || orig == nil {
		return fmt.Sprintf("copy %q or original missing from the output", copyAddr)
	}
	if i := slices.Index(topOrder, o.ID); i < 0 || i+1 >= len(topOrder) || topOrder[i+1] != copyAddr {
		return "the copy is not right after the original in paint order"
	}
	if c.Kind != o.Kind || c.Name != o.Name || c.Master != o.Master || c.Text != o.Text {
		return fmt.Sprintf("copy kind/name/master/text %s/%q/%s/%q, original %s/%q/%s/%q", c.Kind, c.Name, c.Master, c.Text, o.Kind, o.Name, o.Master, o.Text)
	}
	if o.From != nil && o.To != nil {
		// A connector moves by its ends; a dynamic connector's box
		// (its transform) is left for Visio to recompute, as
		// object.move leaves it (stale-values "route").
		if c.From == nil || c.To == nil {
			return "the copy has no ends"
		}
		for _, e := range [][2]*geom.Pt{{c.From, o.From}, {c.To, o.To}} {
			if math.Abs(e[0].X-e[1].X-dupCorpusOffset) > 0.02 || math.Abs(e[0].Y-e[1].Y-dupCorpusOffset) > 0.02 {
				return fmt.Sprintf("copy end %+v, original %+v moved by %v", *e[0], *e[1], dupCorpusOffset)
			}
		}
	} else if o.Box != nil {
		if c.Box == nil {
			return "the copy has no box"
		}
		if math.Abs(c.Box.X-o.Box.X-dupCorpusOffset) > 0.02 || math.Abs(c.Box.Y-o.Box.Y-dupCorpusOffset) > 0.02 || math.Abs(c.Box.W-o.Box.W) > 0.02 || math.Abs(c.Box.H-o.Box.H) > 0.02 {
			return fmt.Sprintf("copy box %+v, original %+v moved by %v", *c.Box, *o.Box, dupCorpusOffset)
		}
	}
	if orig.Box != nil && o.Box != nil && (math.Abs(orig.Box.X-o.Box.X) > 1e-9 || math.Abs(orig.Box.Y-o.Box.Y) > 1e-9) {
		return "the original moved"
	}
	copied := 0
	for _, x := range pg.Objects {
		if x.ID == copyAddr || isUnder(byID, x, copyAddr) {
			copied++
		}
	}
	if len(pg.Objects) != len(before.Objects)+copied {
		return fmt.Sprintf("%d objects became %d with %d copied", len(before.Objects), len(pg.Objects), copied)
	}
	return ""
}

// isUnder reports whether object x is nested in the object at addr,
// following parents through byID (bounded by the number of objects).
func isUnder(byID map[string]*model.Object, x *model.Object, addr string) bool {
	for range len(byID) {
		if x.Parent == "" {
			return false
		}
		if x.Parent == addr {
			return true
		}
		if x = byID[x.Parent]; x == nil {
			return false
		}
	}
	return false
}
