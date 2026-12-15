package apply

import (
	"fmt"
	"os"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// readParagraphID matches a paragraph address in read's markup: the id
// of a <p>, <h1> to <h6> or <li> element.
var readParagraphID = regexp.MustCompile(`<(?:p|h[1-6]|li)\b[^>]*?\sid="([0-9A-F]{8}(?:~[0-9]+)?)"`)

// readAddresses are the counts TestReadAddressesTaken found on one
// document.
type readAddresses struct {
	IDs, TableFirst int
	Missing         []string // address and op that was not_found
}

// TestReadAddressesTaken: every paragraph address docx read shows is
// accepted by the operations (contract section 6): a dry-run
// text.insert at the start of each, in one plan per document, is never
// not_found; table.insert at the first address read shows (a header's
// or footer's when the document has one: A019_min.docx,
// Cool15788_symbolContentControl.docx) is never not_found either.
func TestReadAddressesTaken(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS not set")
	}
	paths := scanCorpus(t, "all", dir, func([]byte) bool { return true })
	var sum readAddresses
	for _, r := range corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, got *readAddresses) {
		b, err := os.ReadFile(f.Path) //nolint:gosec // G304: the corpus the caller named
		if err != nil {
			t.Fatal(err)
		}
		res, err := read.Read(b, "document", "", read.Options{Equation: math.OMMLToLaTeX})
		if err != nil {
			return // a document read refuses has no addresses
		}
		markup, _ := res.Value["markup"].(string)
		var ids []string
		for _, m := range readParagraphID.FindAllStringSubmatch(markup, -1) {
			ids = append(ids, m[1])
		}
		if len(ids) == 0 {
			return
		}
		got.IDs = len(ids)
		inserts := make([]map[string]any, len(ids))
		for i, id := range ids {
			inserts[i] = map[string]any{"op": "text.insert", "at": id, "position": "before", "with": "x"}
		}
		for len(inserts) > 0 {
			i, d := review(t, f.Path, inserts)
			if d == nil {
				break
			}
			if d.Code == "not_found" {
				got.Missing = append(got.Missing, fmt.Sprintf("text.insert %v: %s", inserts[i]["at"], d.Message))
			}
			inserts = slices.Delete(inserts, i, i+1)
		}
		got.TableFirst = 1
		if _, d := review(t, f.Path, []map[string]any{{"op": "table.insert", "at": ids[0], "position": "after", "rows": 1, "columns": 1}}); d != nil && d.Code == "not_found" {
			got.Missing = append(got.Missing, fmt.Sprintf("table.insert %s: %s", ids[0], d.Message))
		}
		for _, m := range got.Missing {
			t.Errorf("read shows an address an operation does not take: %s", m)
		}
	}) {
		sum.IDs += r.Value.IDs
		sum.TableFirst += r.Value.TableFirst
	}
	t.Logf("%d paragraph addresses took text.insert; %d documents took table.insert at their first address", sum.IDs, sum.TableFirst)
}

// review runs ops as a direct-mode plan on path without committing and
// returns the refused op's index and the diagnostic, or nil when the
// plan applies.
func review(t *testing.T, path string, ops []map[string]any) (int, *Diagnostic) {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the corpus the caller named
	if err != nil {
		t.Fatal(err)
	}
	text, err := cli.Marshal(map[string]any{"base": cli.Hash(b), "author": lawAuthor, "change_mode": "direct", "ops": ops})
	if err != nil {
		t.Fatal(err)
	}
	r, err := runText(path, text, Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome != Rejected {
		return 0, nil
	}
	i := 0
	if r.Report != nil && r.Report.StoppedAt >= 0 {
		i = r.Report.StoppedAt
	} else if _, n, ok := strings.Cut(r.Diagnostic.Path, "ops["); ok {
		if _, err := fmt.Sscanf(n, "%d]", &i); err != nil {
			t.Fatalf("refusal without an op: %+v", r.Diagnostic)
		}
	} else {
		t.Fatalf("refusal without an op: %+v", r.Diagnostic)
	}
	return i, r.Diagnostic
}
