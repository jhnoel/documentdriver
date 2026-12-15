package apply

import (
	"errors"
	"math"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
)

// followCorpusCounts are one corpus file's glue-follow tally: moves
// tried, applied, refused and gated; point-glued ends on the moved
// shapes, moved onto their sites (and of those, ends that were off
// their site before), left stale by reason, and failures.
type followCorpusCounts struct {
	moves, ok, refused, gated int
	ends, moved, wasOff       int
	stale                     map[string]int
	refusals                  map[string]int
	bad                       int
}

// followEndRec is one point-glued end of a connector on a moved
// shape: the connector, the end ("from" or "to"), the target and
// its site, and whether the end was on the site before the move.
type followEndRec struct {
	conn, end, target string
	site              int
	wasOn             bool
}

// TestGlueFollowCorpus moves, on every readable page of every
// VSDX_CORPUS drawing, every 2-D shape or group that point-glued
// connector ends are on, by (1 in, 0.5 in), one plan each. Each move
// is counted applied (the output passed the integrity gate in Run),
// refused (operation_failed, by reason) or gated (invalid_output for
// a finding the input already has); anything else fails. On an
// applied move every point-glued end on the shape either reads back
// on its site within 1e-6 in (moved) or is named in stale-values as
// left stale with a reason (counted by reason); an end that is
// neither fails the test. Visio is not available: that Visio keeps
// the moved ends is unverified. It skips without VSDX_CORPUS.
func TestGlueFollowCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *followCorpusCounts) {
		r.stale, r.refusals = map[string]int{}, map[string]int{}
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		sum, err := read.Document(input, "BASE")
		if err != nil {
			return
		}
		inKinds := map[string]bool{}
		if findings, ferr := inputFindings(input); ferr == nil {
			for _, k := range findings {
				inKinds[k] = true
			}
		}
		for _, pe := range sum.Pages {
			page, err := read.PageModel(input, pe.ID, read.Options{Detail: "full"})
			if err != nil {
				continue
			}
			for _, target := range followCorpusTargets(page) {
				followCorpusMove(t, f, r, inKinds, page, target)
			}
		}
	}, corpustest.MaxParallel(2))
	var total followCorpusCounts
	total.stale, total.refusals = map[string]int{}, map[string]int{}
	for _, r := range res {
		if !r.Ran {
			continue
		}
		v := r.Value
		total.moves += v.moves
		total.ok += v.ok
		total.refused += v.refused
		total.gated += v.gated
		total.ends += v.ends
		total.moved += v.moved
		total.wasOff += v.wasOff
		total.bad += v.bad
		for k, n := range v.stale {
			total.stale[k] += n
		}
		for k, n := range v.refusals {
			total.refusals[k] += n
		}
	}
	t.Logf("vsdx glue-follow corpus: %d files; moves %d: applied %d, refused %d, gated %d, failed %d; point-glued ends %d: moved onto their site %d (%d of them off it before), left stale %v; refusals %v",
		len(res), total.moves, total.ok, total.refused, total.gated, total.bad, total.ends, total.moved, total.wasOff, total.stale, total.refusals)
	if !corpustest.Sharded() && total.moved == 0 {
		t.Error("no corpus end followed its target")
	}
}

// followCorpusTargets returns the 2-D shapes and groups of page that
// point-glued connector ends are on, in page order.
func followCorpusTargets(page *model.Page) []string {
	glued := map[uint32]bool{}
	for _, o := range page.Objects {
		for _, g := range []string{o.FromGlue, o.ToGlue} {
			if id, _, ok := followPointGlue(g); ok {
				glued[id] = true
			}
		}
	}
	var out []string
	for _, o := range page.Objects {
		if (o.Kind == model.Shape || o.Kind == model.Group) && glued[lawShapeIDOf(o.ID)] {
			out = append(out, o.ID)
		}
	}
	return out
}

// followCorpusEnds returns the point-glued ends on target in page.
func followCorpusEnds(page *model.Page, target string) []followEndRec {
	id := lawShapeIDOf(target)
	var out []followEndRec
	for _, o := range page.Objects {
		for _, e := range []struct {
			name, glue string
			pt         *geom.Pt
		}{{"from", o.FromGlue, o.From}, {"to", o.ToGlue, o.To}} {
			g, n, ok := followPointGlue(e.glue)
			if !ok || g != id {
				continue
			}
			site, found := followCorpusSite(page, target, n)
			out = append(out, followEndRec{conn: o.ID, end: e.name, target: target, site: n,
				wasOn: found && e.pt != nil && math.Hypot(site.X-e.pt.X, site.Y-e.pt.Y) <= followTolerance})
		}
	}
	return out
}

// followCorpusSite returns site n of object id on page.
func followCorpusSite(page *model.Page, id string, n int) (geom.Pt, bool) {
	for _, o := range page.Objects {
		if o.ID != id {
			continue
		}
		for _, s := range o.Sites {
			if s.N == n {
				return s.Pt, true
			}
		}
	}
	return geom.Pt{}, false
}

// followCorpusMove moves target by (72, 36) pt and counts the result
// into r, checking every point-glued end on it.
func followCorpusMove(t *testing.T, f corpustest.File, r *followCorpusCounts, inKinds map[string]bool, page *model.Page, target string) {
	t.Helper()
	ends := followCorpusEnds(page, target)
	r.moves++
	out := filepath.Join(t.TempDir(), "out"+filepath.Ext(f.Path))
	res, err := Run(f.Path, &ops.Plan{Ops: []ops.Spec{&ops.ObjectMoveSpec{At: target, DX: 72, DY: 36}}}, Options{Out: out})
	var ce *cli.Error
	switch {
	case err == nil:
	case errors.As(err, &ce) && ce.Code == cli.CodeOperationFailed:
		r.refused++
		r.refusals[refusalKind(ce.Message)]++
		return
	case errors.As(err, &ce) && ce.Code == cli.CodeInvalidOutput && inKinds[firstWord(ce.Detail)]:
		r.gated++
		r.refusals["gate: "+firstWord(ce.Detail)]++
		return
	default:
		r.bad++
		t.Errorf("%s: moving %s: %v", f.Name, target, err)
		return
	}
	r.ok++
	stale := ""
	for _, h := range res.Hazards {
		if h.Kind == "stale-values" {
			stale = h.Detail
		}
	}
	data, err := os.ReadFile(out)
	if err != nil {
		r.bad++
		t.Errorf("%s: %v", f.Name, err)
		return
	}
	after, err := read.PageModel(data, page.ID, read.Options{Detail: "full"})
	if err != nil {
		r.bad++
		t.Errorf("%s: reading the output of moving %s: %v", f.Name, target, err)
		return
	}
	for _, e := range ends {
		r.ends++
		var pt *geom.Pt
		for _, o := range after.Objects {
			if o.ID == e.conn {
				pt = o.From
				if e.end == "to" {
					pt = o.To
				}
			}
		}
		site, found := followCorpusSite(after, e.target, e.site)
		if found && pt != nil && math.Hypot(site.X-pt.X, site.Y-pt.Y) <= followTolerance {
			r.moved++
			if !e.wasOn {
				r.wasOff++
			}
			continue
		}
		word := "end"
		if e.end == "from" {
			word = "begin"
		}
		prefix := e.conn + " " + word + " left stale (stale-connector: "
		if i := strings.Index(stale, prefix); i >= 0 {
			reason, _, _ := strings.Cut(stale[i+len(prefix):], ")")
			r.stale[reason]++
			continue
		}
		r.bad++
		t.Errorf("%s: moving %s: %s %s is neither on site %s:%d nor reported stale (stale-values %q)", f.Name, target, e.conn, e.end, e.target, e.site, stale)
	}
}
