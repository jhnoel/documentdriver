package apply

import (
	"bytes"
	"errors"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// lineEndCorpusCounts are one corpus file's line ends tally: pages
// and connectors written back (with shown ends among them), and the
// arrows 1 to 45 set on the first connector: ok, refused, gated,
// failed, and the ok ones whose SVG view drew both arrowheads.
type lineEndCorpusCounts struct {
	pages, connectors, ends        int
	tried, ok, refused, gated, bad int
	drawn                          int
	refusals                       map[string]int
}

// lawSentEnds returns the object.set that sends o's line ends back as
// read shows them ("none" for an end read does not show), and false
// for a connector the suite skips: a line that is "none" (read shows
// no ends whatever is stored) or an end read omits.
func lawSentEnds(o *model.Object) (*ops.ObjectSetSpec, bool) {
	if o.Kind != model.Connector || (o.Line != nil && o.Line.None) || lawLineEndsOmitted(o) {
		return nil, false
	}
	var begin, end *model.LineEnd
	if o.Line != nil {
		begin, end = o.Line.Begin, o.Line.End
	}
	return &ops.ObjectSetSpec{At: o.ID, Line: &ops.LineSpec{
		Begin: lawLineEndSpec(lawLineEnd(begin)),
		End:   lawLineEndSpec(lawLineEnd(end)),
	}}, true
}

// connectorSVG returns the SVG group of object id in svg, up to its
// closing tag, or "" when the view drew no group for it.
func connectorSVG(svg, id string) string {
	i := strings.Index(svg, `<g id="`+id+`"`)
	if i < 0 {
		return ""
	}
	g := svg[i:]
	if j := strings.Index(g, "</g>"); j >= 0 {
		g = g[:j]
	}
	return g
}

// TestLineEndsCorpus runs line ends over every VSDX_CORPUS drawing: on
// every readable page, one plan sends back every connector's begin and
// end as read shows them ("none" where read shows no end), which must
// write nothing; then each built-in arrow 1 to 45 is set at both ends
// of the first connector (in page order) the identity plan sends, one
// plan per arrow, counted ok (read shows the arrow at both ends, by
// name for 4 and 5), refused (operation_failed, named), gated
// (invalid_output whose finding the input already has) or failed,
// which fails the test; an ok output is drawn as SVG and counted
// drawn when the connector's group has two arrowheads of that arrow.
// Visio is not available: that Visio opens the outputs, and draws
// each arrow as its own shape, is not checked here (VE15). It skips
// without VSDX_CORPUS.
func TestLineEndsCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *lineEndCorpusCounts) {
		r.refusals = map[string]int{}
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		sum, err := read.Document(input, "BASE")
		if err != nil {
			return
		}
		var first *model.Object
		var firstModel *model.Page
		firstPage := ""
		for _, pe := range sum.Pages {
			page, err := read.PageModel(input, pe.ID, read.Options{})
			if err != nil {
				continue
			}
			r.pages++
			var specs []ops.Spec
			for _, o := range page.Objects {
				spec, ok := lawSentEnds(o)
				if !ok {
					continue
				}
				specs = append(specs, spec)
				r.connectors++
				if o.Line != nil && (o.Line.Begin != nil || o.Line.End != nil) {
					r.ends++
				}
				if first == nil {
					first, firstModel, firstPage = o, page, page.ID
				}
			}
			if len(specs) == 0 {
				continue
			}
			out := filepath.Join(t.TempDir(), "same"+filepath.Ext(f.Path))
			if _, err := Run(f.Path, &ops.Plan{Ops: specs}, Options{Out: out}); err != nil {
				t.Errorf("%s %s: sending read's line ends back: %v", f.Name, pe.ID, err)
				continue
			}
			if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
				t.Errorf("%s %s: sending read's line ends back wrote the output", f.Name, pe.ID)
			}
		}
		if first == nil {
			return
		}
		inKinds := map[string]bool{}
		if findings, ferr := inputFindings(input); ferr == nil {
			for _, k := range findings {
				inKinds[k] = true
			}
		}
		for n := 1; n <= vsd.ArrowMax; n++ {
			r.tried++
			ix := strconv.Itoa(n)
			want := ix
			if name, named := vsd.ArrowNames[ix]; named {
				want = name
			}
			out := filepath.Join(t.TempDir(), "arrow"+ix+filepath.Ext(f.Path))
			_, err := Run(f.Path, &ops.Plan{Ops: []ops.Spec{&ops.ObjectSetSpec{At: first.ID, Line: &ops.LineSpec{
				Begin: &ops.LineEndSpec{Arrow: ix}, End: &ops.LineEndSpec{Arrow: ix},
			}}}}, Options{Out: out})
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
				r.bad++
				t.Errorf("%s: arrow %s on %s: %v", f.Name, ix, first.ID, err)
				continue
			}
			if lineEndsOf(firstModel, first.ID) == [2]string{want, want} {
				// Already the arrow: a no-op writes nothing.
				if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
					r.bad++
					t.Errorf("%s: arrow %s on %s, already shown, wrote the output", f.Name, ix, first.ID)
					continue
				}
				out = f.Path
			}
			data, err := os.ReadFile(out)
			if err != nil {
				r.bad++
				t.Errorf("%s: %v", f.Name, err)
				continue
			}
			after, err := read.PageModel(data, firstPage, read.Options{})
			if err != nil {
				r.bad++
				t.Errorf("%s: reading the output: %v", f.Name, err)
				continue
			}
			got := lineEndsOf(after, first.ID)
			if got[0] != want || got[1] != want {
				r.bad++
				t.Errorf("%s: arrow %s on %s reads back %v, want %q at both ends", f.Name, ix, first.ID, got, want)
				continue
			}
			r.ok++
			var b bytes.Buffer
			if err := read.WritePageSVG(&b, data, "BASE", firstPage, read.Options{}); err != nil {
				t.Errorf("%s: drawing arrow %s: %v", f.Name, ix, err)
				continue
			}
			if strings.Count(connectorSVG(b.String(), first.ID), `data-arrow="`+want+`"`) == 2 {
				r.drawn++
			} else if n == 1 {
				t.Logf("%s: %s not drawn with arrowheads: %.300s", f.Name, first.ID, connectorSVG(b.String(), first.ID))
			}
		}
	}, corpustest.MaxParallel(2))
	var total lineEndCorpusCounts
	total.refusals = map[string]int{}
	for _, r := range res {
		if !r.Ran {
			continue
		}
		v := r.Value
		total.pages += v.pages
		total.connectors += v.connectors
		total.ends += v.ends
		total.tried += v.tried
		total.ok += v.ok
		total.refused += v.refused
		total.gated += v.gated
		total.bad += v.bad
		total.drawn += v.drawn
		for k, n := range v.refusals {
			total.refusals[k] += n
		}
	}
	t.Logf("vsdx line ends corpus: %d files; identity %d pages, %d connectors (%d with an end shown); arrows 1-45 on the first connector: %d tried, ok %d (drawn %d), refused %d, gated %d, failed %d; refusals %v",
		len(res), total.pages, total.connectors, total.ends, total.tried, total.ok, total.drawn, total.refused, total.gated, total.bad, total.refusals)
	if !corpustest.Sharded() && total.ok == 0 {
		t.Error("no corpus arrow write succeeded")
	}
}

// lineEndsOf returns the begin and end arrows read shows for object
// id of p ("none" for an end read does not show, "?" for a missing
// object).
func lineEndsOf(p *model.Page, id string) [2]string {
	for _, o := range p.Objects {
		if o.ID != id {
			continue
		}
		var begin, end *model.LineEnd
		if o.Line != nil {
			begin, end = o.Line.Begin, o.Line.End
		}
		return [2]string{lawLineEnd(begin).arrow, lawLineEnd(end).arrow}
	}
	return [2]string{"?", "?"}
}
