package apply

import (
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
)

// themeIdentityCounts are one corpus file's tally: pages sent,
// objects whose fill or line read shows from the theme, and objects
// object.set refuses (operation_failed at the op's at: a container,
// a stencil), dropped from the plan.
type themeIdentityCounts struct {
	pages, fills, lines, refused int
}

// themeSendBack applies specs to f's drawing as one plan, which must
// write nothing; an op refused with operation_failed at its own
// address (ops[i].at) is counted and dropped and the rest is sent
// again, at most once per op.
func themeSendBack(t *testing.T, f corpustest.File, page string, specs []ops.Spec, c *themeIdentityCounts) {
	for len(specs) > 0 {
		out := filepath.Join(t.TempDir(), "same"+filepath.Ext(f.Path))
		_, err := Run(f.Path, &ops.Plan{Ops: specs}, Options{Out: out})
		var ce *cli.Error
		if errors.As(err, &ce) && ce.Code == cli.CodeOperationFailed && strings.HasPrefix(ce.Path, "ops[") && strings.HasSuffix(ce.Path, "].at") {
			if i, convErr := strconv.Atoi(strings.TrimSuffix(strings.TrimPrefix(ce.Path, "ops["), "].at")); convErr == nil && i >= 0 && i < len(specs) {
				c.refused++
				specs = append(specs[:i:i], specs[i+1:]...)
				continue
			}
		}
		if err != nil {
			t.Errorf("%s %s: sending read's theme fill and line back: %v", f.Name, page, err)
			return
		}
		if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
			t.Errorf("%s %s: sending read's theme fill and line back wrote the output", f.Name, page)
		}
		return
	}
}

// themeSentStyle returns the object.set that sends o's fill and line
// back as read shows them when either has origin theme, and false
// when neither does or o is not a writable kind. A fill sends its
// hex (read shows a theme fill solid, with no pattern); a line its
// weight, colour and dash, each only when shown.
func themeSentStyle(o *model.Object) (*ops.ObjectSetSpec, bool) {
	if !lawWritableKind(o.Kind) || o.Origins == nil {
		return nil, false
	}
	spec := &ops.ObjectSetSpec{At: o.ID}
	if o.Origins["fill"] == "theme" && o.Fill != nil && !o.Fill.None && o.Fill.Pattern == "" {
		spec.Fill = &ops.PaintSpec{Hex: o.Fill.Hex}
	}
	if l := o.Line; o.Origins["line"] == "theme" && l != nil && !l.None {
		ls := &ops.LineSpec{Color: l.Color, Dash: l.Dash}
		if l.HasW {
			w := l.W
			ls.W = &w
		}
		spec.Line = ls
	}
	if spec.Fill == nil && spec.Line == nil {
		return nil, false
	}
	return spec, true
}

// TestThemeIdentityCorpus checks the identity law for theme values on
// every VSDX_CORPUS drawing: on every readable page, one plan sends
// back the fill and line of every object whose fill or line read
// shows with origin theme, exactly as read shows them, and must write
// nothing (the Themed cells and their THEMEVAL formulas stay). Visio
// is not available: that Visio shows the same colours is not checked
// (VE theme). It skips without VSDX_CORPUS.
func TestThemeIdentityCorpus(t *testing.T) {
	dir := corpusDir(t)
	if dir == "" || os.Getenv("VSDX_CORPUS") == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, c *themeIdentityCounts) {
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		sum, err := read.Document(input, "BASE")
		if err != nil {
			return
		}
		for _, pe := range sum.Pages {
			page, err := read.PageModel(input, pe.ID, read.Options{Detail: "full"})
			if err != nil {
				continue
			}
			var specs []ops.Spec
			for _, o := range page.Objects {
				spec, ok := themeSentStyle(o)
				if !ok {
					continue
				}
				if spec.Fill != nil {
					c.fills++
				}
				if spec.Line != nil {
					c.lines++
				}
				specs = append(specs, spec)
			}
			if len(specs) == 0 {
				continue
			}
			c.pages++
			themeSendBack(t, f, pe.ID, specs, c)
		}
	})
	var total themeIdentityCounts
	for _, x := range res {
		total.pages += x.Value.pages
		total.fills += x.Value.fills
		total.lines += x.Value.lines
		total.refused += x.Value.refused
	}
	t.Logf("pages %d, theme fills %d, theme lines %d sent back; %d objects refused by object.set", total.pages, total.fills, total.lines, total.refused)
}
