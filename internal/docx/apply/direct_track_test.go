package apply

import (
	"errors"
	"maps"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// The change-mode rule R9 of the rulings of 2026-12-15: for docx text
// operations, direct mode leaves what track mode followed by
// revision.accept of all its changes leaves. directTrackAccept is that
// rule as a test helper, run on every row of the B8 and B10 tests.

// applySpecs applies the operations specs in mode to a copy of src
// written to dst (reviewed, then committed). A refusal is returned as a
// refusal error, and dst is then a copy of src.
func applySpecs(t *testing.T, src, dst, mode string, specs ...ops.Spec) error {
	t.Helper()
	if err := laws.CopyFile(src, dst); err != nil {
		return err
	}
	text := planOf(t, dst, mode, specs...)
	r, err := runText(dst, text, Options{View: viewOpt})
	if err != nil {
		return err
	}
	if r.Outcome == Rejected {
		return refusal{r.Diagnostic}
	}
	c, err := runText(dst, text, Options{Commit: r.PreviewKey, Now: "2026-01-01T00:00:00Z", View: viewOpt})
	if err != nil {
		return err
	}
	if c.Outcome == Rejected {
		return refusal{c.Diagnostic}
	}
	return sameHazards(c)
}

// volatileAttr matches the attributes two runs of one plan may write
// differently and that say nothing about the content: revision session
// ids (w:rsid*), paragraph and text ids (w14:paraId, w14:textId) and
// revision and annotation ids (w:id).
var volatileAttr = regexp.MustCompile(` (?:w:rsid[A-Za-z]*|w14:paraId|w14:textId|w:id)="[^"]*"`)

// storyPart matches the file name of a story part or of its relationships.
var storyPart = regexp.MustCompile(`^(document|header\d*|footer\d*|footnotes|endnotes|comments)\.xml$`)

// storyParts returns the story parts of the package at path (the
// document, headers, footers, footnotes, endnotes and comments) and
// their relationships, by name, modulo volatileAttr.
func storyParts(t *testing.T, path string) map[string]string {
	t.Helper()
	out := map[string]string{}
	for name, body := range zipEntries(t, mustRead(t, path)) {
		base := strings.TrimSuffix(filepath.Base(name), ".rels")
		if !strings.HasPrefix(name, "word/") || !storyPart.MatchString(base) {
			continue
		}
		out[name] = volatileAttr.ReplaceAllString(string(body), "")
	}
	return out
}

// directTrackAccept applies specs to src in direct mode, and in track
// mode followed by revision.accept of every revision, and fails t unless
// both apply (or both are refused with the same code and path) and the
// two outputs read the same at read's fullest detail (project) and hold
// the same story parts modulo volatileAttr. It returns the direct and
// the settled outputs ("" when refused) and the direct refusal.
func directTrackAccept(t *testing.T, name, src string, specs ...ops.Spec) (direct, settled string, err error) {
	t.Helper()
	return modeLaw(t, name, src, false, specs...)
}

// directTrackAcceptRuns is directTrackAccept comparing the story parts
// also modulo where adjacent plain runs (no run properties) split
// (plainRunSplit): paragraph.replace keeps the unchanged characters of
// a run in direct mode but only whole unchanged words in track mode, a
// difference read does not show and the rulings did not change.
func directTrackAcceptRuns(t *testing.T, name, src string, specs ...ops.Spec) (direct, settled string, err error) {
	t.Helper()
	return modeLaw(t, name, src, true, specs...)
}

// plainRunSplit matches the boundary between two adjacent runs without
// run properties, each holding text.
var plainRunSplit = regexp.MustCompile(`</w:t></w:r><w:r><w:t(?: xml:space="preserve")?>`)

// modeLaw is directTrackAccept, also modulo plain run splits when runs.
func modeLaw(t *testing.T, name, src string, runs bool, specs ...ops.Spec) (direct, settled string, err error) {
	t.Helper()
	dir := t.TempDir()
	direct, track, settled := filepath.Join(dir, "direct.docx"), filepath.Join(dir, "track.docx"), filepath.Join(dir, "settled.docx")
	derr := applySpecs(t, src, direct, laws.Direct, specs...)
	terr := applySpecs(t, src, track, laws.Track, specs...)
	var dr, tr refusal
	switch {
	case derr != nil && !errors.As(derr, &dr), terr != nil && !errors.As(terr, &tr):
		t.Fatalf("%s: direct %v, track %v", name, derr, terr)
	case derr != nil || terr != nil:
		if derr == nil || terr == nil || dr.d.Code != tr.d.Code || dr.d.Path != tr.d.Path {
			t.Errorf("%s: direct refused %v, track refused %v", name, derr, terr)
		}
		return "", "", derr
	}
	if err := settleFile(track, settled, true); err != nil {
		t.Fatalf("%s: accepting the tracked output: %v", name, err)
	}
	pd, err := projectNoSource(direct)
	if err != nil {
		t.Fatal(err)
	}
	ps, err := projectNoSource(settled)
	if err != nil {
		t.Fatal(err)
	}
	if pd != ps {
		t.Errorf("%s: direct does not read as track then accept: %s", name, firstDifference(ps, pd))
	}
	sd, ss := storyParts(t, direct), storyParts(t, settled)
	if runs {
		for _, m := range []map[string]string{sd, ss} {
			for k, v := range m {
				m[k] = plainRunSplit.ReplaceAllString(strings.ReplaceAll(v, ` xml:space="preserve"`, ""), "")
			}
		}
	}
	names := map[string]bool{}
	for k := range sd {
		names[k] = true
	}
	for k := range ss {
		names[k] = true
	}
	for _, part := range slices.Sorted(maps.Keys(names)) {
		if sd[part] != ss[part] {
			t.Errorf("%s: %s differs between direct and track then accept: %s", name, part, firstDifference(ss[part], sd[part]))
		}
	}
	return direct, settled, nil
}
