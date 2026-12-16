// Package conformance holds the Go tests of the docx inputs of the
// conformance gate (ooxml-conformance.py): the fixtures under docx/sources
// and testdata/docx/lazy.docx, built here, and docx-plans.jsonl.
package conformance

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/docx/apply"
	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// sourceDir holds the gate's own docx fixtures, relative to the root.
const sourceDir = "tools/conformance/docx/sources"

// update reports whether the run rewrites the fixtures.
func update() bool { return os.Getenv("DOCX_UPDATE_FIXTURES") == "1" }

// handmade are the fixtures built from the XML of fixtures_test.go, by
// path relative to the root.
func handmade() map[string][]byte {
	return map[string][]byte{
		sourceDir + "/mixed.docx":         buildPackage(mixedParts()),
		sourceDir + "/sections.docx":      buildPackage(sectionParts()),
		sourceDir + "/dirty.docx":         buildPackage(dirtyParts()),
		sourceDir + "/dupname.docx":       dupPackage(),
		sourceDir + "/badroot.docx":       badRootPackage(),
		sourceDir + "/malformed.docx":     malformedPackage(),
		sourceDir + "/loose-comment.docx": buildPackage(looseCommentParts()),
		"testdata/docx/lazy.docx":         lazyPackage(),
	}
}

// formHTML is form.docx's body: a notice with a running header holding a
// page field, a numbered list and a footnote.
const formHTML = `<section><header><p>Case file, page <page-number></page-number></p></header>` +
	`<p style="text-align:center;font-size:14pt;"><b>NOTICE OF REVIEW</b></p>` +
	`<ol><li>Items 1 to 14 are pending.</li><li>Item 15 was withdrawn.</li></ol>` +
	`<p>The applicant may name a representative, and the method of contact is the one the form gives.</p>` +
	`<p style="text-align:center;"><b>Filing dates</b></p>` +
	`<p>The request was received in June and answered in July.<footnote>See the guide.</footnote></p></section>`

// commentsHTML is the body of comments.docx and comment-types.docx.
const commentsHTML = `<p>RECORD SHARING NOTE</p>` +
	`<p>This note takes effect on 15 January between two example companies.</p>` +
	`<p>1. Confidential Records. For the purposes of this note, Confidential Records are any information one party marks so, orally or in writing.</p>` +
	`<p>2. Term. The duties in this note last five years.</p>` +
	`<p>3. Law. This note follows the law of the place where it was signed.</p>`

// commentOps anchor four comments in commentsHTML, two on words and two
// on paragraphs' parts, answer the second and resolve the third.
var commentOps = []string{
	`[{"op":"comment.add","at":"P2","select":"15 January","text":"Please confirm the date."},
	{"op":"comment.add","at":"P3","select":"orally or in writing","text":"Should oral notice be confirmed in writing?"},
	{"op":"comment.add","at":"P4","select":"five years","text":"Five years is fine."},
	{"op":"comment.add","at":"P5","text":"Name the place."}]`,
	`[{"op":"comment.reply","at":"comment:1","text":"Yes, within 30 days."},
	{"op":"comment.set_status","at":"comment:2","status":"resolved"}]`,
}

// made returns the fixtures the tool itself makes, by path relative to
// the root: docx create on HTML, then plans in direct mode with a fixed
// clock.
func made(t *testing.T) map[string][]byte {
	t.Helper()
	comments := build(t, commentsHTML, commentOps...)
	return map[string][]byte{
		sourceDir + "/blank.docx":         build(t, "<p></p>"),
		sourceDir + "/form.docx":          build(t, formHTML, `[{"op":"bookmark.add","at":"P5","name":"FilingDates"}]`),
		sourceDir + "/comments.docx":      comments,
		sourceDir + "/comment-types.docx": oldCommentTypes(comments),
	}
}

// build returns docx create's document for html with each list of
// operations applied; "P<n>" in an at field stands for the address of
// the nth body paragraph.
func build(t *testing.T, html string, lists ...string) []byte {
	t.Helper()
	b, err := create.Build(html)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "made.docx")
	for _, list := range lists {
		for i, para := range paragraphs(t, b) {
			list = strings.ReplaceAll(list, `"P`+strconv.Itoa(i+1)+`"`, `"`+para.id+`"`)
		}
		if err := os.WriteFile(path, b, 0o600); err != nil {
			t.Fatal(err)
		}
		p, errs := ops.ParsePlan([]byte(`{"author":"Reviewer","change_mode":"direct","ops":` + list + `}`))
		if errs != nil {
			t.Fatal(errs)
		}
		p.Base = ops.SourceHash(read.SourceHash(b))
		res, err := apply.Run(path, p, apply.Options{Commit: p.PreviewKey(), IDs: ids.Fixed(1, time.Date(2000, 1, 1, 0, 0, 0, 0, time.UTC))})
		if err != nil {
			t.Fatal(err)
		}
		if res.Outcome != apply.Committed {
			t.Fatalf("%s: %s %+v", list, res.Outcome, res.Diagnostic)
		}
		b = res.Snapshot
	}
	return b
}

// paragraph is a paragraph as docx find lists it.
type paragraph struct{ id, text string }

// paragraphs lists every paragraph find lists in b.
func paragraphs(t *testing.T, b []byte) []paragraph {
	t.Helper()
	r, err := read.Find(b, "", false, "markup", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	var out []paragraph
	for _, m := range r.Value["matches"].([]any) {
		o := m.(read.Object)
		id, _ := o["id"].(string)
		text, _ := o["text"].(string)
		out = append(out, paragraph{id, text})
	}
	return out
}

// TestFixtures keeps the docx fixtures equal to their builders: a
// handmade one byte for byte; one the tool makes in what plans depend
// on, its paragraphs' addresses and text, so that a change to the bytes
// docx create writes does not make it stale. DOCX_UPDATE_FIXTURES=1
// rewrites the files.
func TestFixtures(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	check := func(files map[string][]byte, same func(got, want []byte) bool) {
		for name, want := range files {
			path := filepath.Join(root, filepath.FromSlash(name))
			if update() {
				if err := os.WriteFile(path, want, 0o644); err != nil { //nolint:gosec // G306: a committed fixture
					t.Fatal(err)
				}
				continue
			}
			got, err := os.ReadFile(path) //nolint:gosec // G304: a committed fixture
			if err != nil {
				t.Fatal(err)
			}
			if !same(got, want) {
				t.Errorf("%s is stale: run DOCX_UPDATE_FIXTURES=1 go test ./tools/conformance -run TestFixtures", name)
			}
		}
	}
	check(handmade(), bytes.Equal)
	check(made(t), func(got, want []byte) bool { return slices.Equal(paragraphs(t, got), paragraphs(t, want)) })
}

// TestPlansParse: every plan of docx-plans.jsonl is valid in the agent
// contract, in both change modes, names one source, and has an id of its
// own. Whether it applies is for the gate to say: a document may refuse
// it. A source in the repository exists; a corpus one is the gate's to
// find.
func TestPlansParse(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	text, err := os.ReadFile("docx-plans.jsonl")
	if err != nil {
		t.Fatal(err)
	}
	seen := map[string]bool{}
	for line := range strings.Lines(string(text)) {
		var p struct {
			ID     string          `json:"id"`
			Source string          `json:"source"`
			Corpus string          `json:"corpus"`
			Ops    json.RawMessage `json:"ops"`
		}
		if err := json.Unmarshal([]byte(line), &p); err != nil {
			t.Fatal(err)
		}
		if p.ID == "" || seen[p.ID] {
			t.Errorf("plan id %q is empty or repeated", p.ID)
		}
		seen[p.ID] = true
		if (p.Source == "") == (p.Corpus == "") {
			t.Errorf("%s names both or neither of source and corpus", p.ID)
		}
		if p.Source != "" {
			if _, err := os.Stat(filepath.Join(root, filepath.FromSlash(p.Source))); err != nil {
				t.Errorf("%s: %v", p.ID, err)
			}
		}
		checkPlan(t, p.ID, string(p.Ops))
	}
	if len(seen) == 0 {
		t.Error("no plans")
	}
}

// TestStrictPlansParse: every plan of docx-strict-plans.json, with its
// placeholders filled as the gate fills them, is valid in the agent
// contract.
func TestStrictPlansParse(t *testing.T) {
	text, err := os.ReadFile("docx-strict-plans.json")
	if err != nil {
		t.Fatal(err)
	}
	var plans []struct {
		ID  string          `json:"id"`
		Ops json.RawMessage `json:"ops"`
	}
	if err := json.Unmarshal(text, &plans); err != nil {
		t.Fatal(err)
	}
	fill := strings.NewReplacer("@P", "0000000A", "@WORD", "word", "@TABLE", "table:1")
	for _, p := range plans {
		checkPlan(t, p.ID, fill.Replace(string(p.Ops)))
	}
}

// checkPlan reports a plan with these operations that the contract
// refuses in either change mode.
func checkPlan(t *testing.T, id, list string) {
	t.Helper()
	for _, mode := range []string{"track", "direct"} {
		if _, errs := ops.ParsePlan([]byte(`{"author":"Conformance","change_mode":"` + mode + `","ops":` + list + `}`)); errs != nil {
			t.Errorf("%s (%s): %v", id, mode, errs)
		}
	}
}
