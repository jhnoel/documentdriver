package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/linkurl"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
)

// linkCorpusCounts are one corpus file's hyperlinks tally: objects
// written back (with stored hyperlinks among them), and the new
// hyperlink on the first object: ok, refused, gated, failed.
type linkCorpusCounts struct {
	identity, stored               int
	tried, ok, refused, gated, bad int
	refusals                       map[string]int
	// addresses counts the stored addresses by class under rulings F3.
	addresses map[string]int
}

// linkCorpusAddress is the hyperlink the corpus pass sets.
const linkCorpusAddress = "https://example.com/corpus"

// TestHyperlinksCorpus runs hyperlinks over every VSDX_CORPUS drawing:
// on every readable page, one plan writes back the hyperlinks read
// shows for every shape, group, connector and picture ([] for most),
// which must write nothing (no output file); then the first top-level
// object of the first page gets a new hyperlink in its own plan,
// counted ok (the output passes the integrity gate and read shows the
// list as set, origin local), refused (operation_failed, named),
// gated (invalid_output whose finding the input already has) or
// failed, which fails the test. Visio is not available: that Visio
// opens the outputs is not checked here. It skips without
// VSDX_CORPUS.
func TestHyperlinksCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *linkCorpusCounts) {
		r.refusals, r.addresses = map[string]int{}, map[string]int{}
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		sum, err := read.Document(input, "BASE")
		if err != nil || len(sum.Pages) == 0 {
			return
		}
		for _, pe := range sum.Pages {
			page, err := read.PageModel(input, pe.ID, read.Options{Detail: "full"})
			if err != nil {
				continue
			}
			var specs []ops.Spec
			for _, o := range page.Objects {
				if !lawWritableKind(o.Kind) && o.Kind != model.Picture {
					continue
				}
				links, ok := lawHyperlinks(o)
				if !ok {
					continue
				}
				if len(links) > 0 {
					r.stored++
				}
				for _, l := range links {
					if l.Address != "" {
						r.addresses[addressClass(l.Address)]++
					}
				}
				specs = append(specs, &ops.ObjectSetSpec{At: o.ID, Hyperlinks: &links})
			}
			if len(specs) == 0 {
				continue
			}
			r.identity += len(specs)
			out := filepath.Join(t.TempDir(), "same"+filepath.Ext(f.Path))
			if _, err := Run(f.Path, &ops.Plan{Ops: specs}, Options{Out: out}); err != nil {
				t.Errorf("%s %s: writing read's hyperlinks back: %v", f.Name, pe.ID, err)
				continue
			}
			if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
				t.Errorf("%s %s: writing read's hyperlinks back wrote the output", f.Name, pe.ID)
			}
		}
		page, err := read.PageModel(input, sum.Pages[0].ID, read.Options{Detail: "full"})
		if err != nil {
			return
		}
		var first *model.Object
		for _, o := range page.Objects {
			if o.Parent == "" {
				first = o
				break
			}
		}
		if first == nil {
			return
		}
		r.tried++
		want, _ := lawHyperlinks(first)
		want = append(want, ops.HyperlinkSpec{Name: "Corpus_link", Address: linkCorpusAddress, Description: "corpus", NewWindow: true})
		out := filepath.Join(t.TempDir(), "out"+filepath.Ext(f.Path))
		_, err = Run(f.Path, &ops.Plan{Ops: []ops.Spec{&ops.ObjectSetSpec{At: first.ID, Hyperlinks: &want}}}, Options{Out: out})
		inKinds := map[string]bool{}
		if findings, ferr := inputFindings(input); ferr == nil {
			for _, k := range findings {
				inKinds[k] = true
			}
		}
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
			t.Errorf("%s: hyperlinks on %s: %v", f.Name, first.ID, err)
			return
		}
		data, err := os.ReadFile(out)
		if err != nil {
			r.bad++
			t.Errorf("%s: %v", f.Name, err)
			return
		}
		after, err := read.PageModel(data, sum.Pages[0].ID, read.Options{Detail: "full"})
		if err != nil {
			r.bad++
			t.Errorf("%s: reading the output: %v", f.Name, err)
			return
		}
		for _, o := range after.Objects {
			if o.ID != first.ID {
				continue
			}
			got, _ := lawHyperlinks(o)
			if len(got) != len(want) || got[len(got)-1] != want[len(want)-1] || o.Origins["hyperlinks"] != "local" {
				r.bad++
				t.Errorf("%s: %s hyperlinks read back %+v (origin %q), want %+v", f.Name, first.ID, got, o.Origins["hyperlinks"], want)
				return
			}
			r.ok++
			return
		}
		r.bad++
		t.Errorf("%s: %s missing from the output", f.Name, first.ID)
	}, corpustest.MaxParallel(2))
	var total linkCorpusCounts
	total.refusals, total.addresses = map[string]int{}, map[string]int{}
	for _, r := range res {
		if !r.Ran {
			continue
		}
		v := r.Value
		total.identity += v.identity
		total.stored += v.stored
		total.tried += v.tried
		total.ok += v.ok
		total.refused += v.refused
		total.gated += v.gated
		total.bad += v.bad
		for k, n := range v.refusals {
			total.refusals[k] += n
		}
		for k, n := range v.addresses {
			total.addresses[k] += n
		}
	}
	t.Logf("vsdx hyperlinks corpus: %d files; identity %d objects (%d with stored hyperlinks); new link on %d: ok %d, refused %d, gated %d, failed %d; refusals %v",
		len(res), total.identity, total.stored, total.tried, total.ok, total.refused, total.gated, total.bad, total.refusals)
	t.Logf("stored addresses sent back, by class (rulings F3): %v", total.addresses)
	if !corpustest.Sharded() && total.ok == 0 {
		t.Error("no corpus hyperlink write succeeded")
	}
}

// addressClass is a stored address's class under rulings F3: allowed
// (linkurl.Allowed), another scheme (named) or no scheme.
func addressClass(a string) string {
	if linkurl.Allowed(a) {
		return "allowed"
	}
	if s, ok := linkurl.Scheme(strings.Trim(a, " ")); ok {
		return "other scheme " + ascii.Lower(s)
	}
	return "no scheme"
}
