package apply

import (
	"fmt"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// reviseAll returns a run of text.revise in direct mode, "t" to "T"
// everywhere in a document with this body.
func reviseAll(t *testing.T, body string) (func() error, error) {
	t.Helper()
	return reviseAllNS(t, nsDecl, body)
}

// reviseAllNS is reviseAll with the namespace declarations ns.
func reviseAllNS(t *testing.T, ns, body string) (func() error, error) {
	t.Helper()
	path := writeDocxNS(t, ns, body)
	p, d := ops.ParsePlan(planOf(t, path, "direct", &ops.ReviseText{All: true, Edits: []ops.TextEdit{{Select: "t", With: "T", All: true}}}))
	if d != nil {
		return nil, fmt.Errorf("%s", d)
	}
	opt := Options{Commit: true, Out: filepath.Join(t.TempDir(), "out.docx"), Now: "2026-01-01T00:00:00Z", View: viewOpt}
	return func() error {
		r, err := Run(path, p, opt)
		if err == nil && r.Outcome != Committed {
			err = fmt.Errorf("%s: %+v", r.Outcome, r.Diagnostic)
		}
		return err
	}, nil
}

// TestScalingReviseParagraphs: a revision of every paragraph costs in
// proportion to their number; settling one paragraph's edits does not
// walk the whole story.
func TestScalingReviseParagraphs(t *testing.T) {
	setup := func(n int) (func() error, error) {
		var b strings.Builder
		for i := range n {
			fmt.Fprintf(&b, `<w:p w14:paraId="%08X"><w:r><w:t>at it</w:t></w:r></w:p>`, i+1)
		}
		return reviseAll(t, b.String())
	}
	laws.Scales(t, "docx apply text.revise, every paragraph", setup)
	laws.TimeScales(t, "docx apply text.revise, every paragraph", setup)
}

// TestScalingReviseOneParagraph: many edits in one paragraph read it a
// fixed number of times each. Every reading allocates the paragraph's
// segments, so the bytes allocated bound the readings.
func TestScalingReviseOneParagraph(t *testing.T) {
	const edits, most = 200, 150 << 20
	run, err := reviseAll(t, `<w:p w14:paraId="00000001"><w:r><w:t>`+strings.Repeat("at ", edits)+`z</w:t></w:r></w:p>`)
	if err != nil {
		t.Fatal(err)
	}
	c, err := laws.Measure(1, run)
	if err != nil {
		t.Fatal(err)
	}
	t.Logf("%d edits: %d bytes", edits, c.Bytes)
	if c.Bytes > most {
		t.Errorf("%d edits of one paragraph allocate %d bytes, want at most %d", edits, c.Bytes, most)
	}
}
