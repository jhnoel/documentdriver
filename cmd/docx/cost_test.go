package main

import (
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// costParagraphs is the size of the document the cost checks use.
const costParagraphs = 4000

// costInput writes a created document of n paragraphs (bold, italic and
// a link each, a heading every fifty) and a direct plan that replaces its
// middle paragraph, and returns their paths.
func costInput(tb testing.TB, n int) (doc, plan string) {
	tb.Helper()
	var b strings.Builder
	for i := 1; i <= n; i++ {
		if i%50 == 1 {
			fmt.Fprintf(&b, "<h2>Section %d</h2>\n", i)
		}
		fmt.Fprintf(&b, `<p>Paragraph %d has <b>bold</b>, <i>italic</i> and <a href="https://example.com/%d">a link</a> in ordinary text.</p>`+"\n", i, i)
	}
	data, err := create.Build(b.String())
	if err != nil {
		tb.Fatal(err)
	}
	d, err := model.OpenDocument(data)
	if err != nil {
		tb.Fatal(err)
	}
	all := d.XML.AllParagraphs()
	mid := d.ParaIDs().IDs[all[len(all)/2]].ID
	dir := tb.TempDir()
	doc, plan = filepath.Join(dir, "in.docx"), filepath.Join(dir, "plan.json")
	if err := os.WriteFile(doc, data, 0o600); err != nil {
		tb.Fatal(err)
	}
	text := `{"change_mode":"direct","ops":[{"op":"paragraph.replace","at":"` + mid + `","html":"<p>Replaced text.</p>"}]}`
	if err := os.WriteFile(plan, []byte(text), 0o600); err != nil {
		tb.Fatal(err)
	}
	return doc, plan
}

// runQuiet runs the command line with its output discarded and fails
// on a nonzero exit.
func runQuiet(args ...string) error {
	if c := run(args, io.Discard, io.Discard, options()); c != 0 {
		return fmt.Errorf("docx %v: exit %d", args, c)
	}
	return nil
}

// maxApplyOverRead is the most bytes `docx apply` of one paragraph may
// allocate for each byte `docx read` allocates on the same document of
// costParagraphs paragraphs. Measured 4.28; 4.56 when the CLI counted
// the input's and the output's paragraphs again (apply.ParagraphCount,
// which hashes every paragraph) instead of taking the count apply made
// (Result.Paragraphs). docs/design.md (Scaling and memory budget) puts
// apply at three times read in time and peak memory; in bytes allocated
// the integrity gate and the plan's verify, which parse the changed part
// of the input and the output, keep it above that.
const maxApplyOverRead = 4.4

// TestApplyCostAgainstRead is the budget of a one-paragraph edit in
// bytes allocated, which are deterministic: the whole `docx apply`
// command allocates at most maxApplyOverRead times `docx read` of the
// same document.
func TestApplyCostAgainstRead(t *testing.T) {
	if laws.RaceEnabled {
		t.Skip("allocation is not measured under the race detector")
	}
	doc, plan := costInput(t, costParagraphs)
	out := filepath.Join(t.TempDir(), "out.docx")
	measure := func(args ...string) laws.Cost {
		t.Helper()
		if err := runQuiet(args...); err != nil { // warm: lazy tables
			t.Fatal(err)
		}
		c, err := laws.Measure(1, func() error { return runQuiet(args...) })
		if err != nil {
			t.Fatal(err)
		}
		return c
	}
	read := measure("read", doc)
	apply := measure("apply", doc, plan, "-o", out)
	ratio := float64(apply.Bytes) / float64(read.Bytes)
	t.Logf("at %d paragraphs: read %d B, %d allocs; apply %d B, %d allocs; bytes ratio %.2f (budget %.2f)",
		costParagraphs, read.Bytes, read.Mallocs, apply.Bytes, apply.Mallocs, ratio, maxApplyOverRead)
	if ratio > maxApplyOverRead {
		t.Errorf("docx apply of one paragraph allocated %.2f times docx read (%d B vs %d B), budget %.2f", ratio, apply.Bytes, read.Bytes, maxApplyOverRead)
	}
}

// BenchmarkApplyCLI runs the whole `docx apply` command (decode, apply,
// result) replacing one paragraph of a created document.
func BenchmarkApplyCLI(b *testing.B) {
	doc, plan := costInput(b, costParagraphs)
	out := filepath.Join(b.TempDir(), "out.docx")
	b.ReportAllocs()
	for b.Loop() {
		if err := runQuiet("apply", doc, plan, "-o", out); err != nil {
			b.Fatal(err)
		}
	}
}
