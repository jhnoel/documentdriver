package apply

import (
	"bytes"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// textBoxBody is a body whose first paragraph holds a VML text box (read
// shows it as a placeholder) with a tracked insertion in a paragraph of
// its own, then a paragraph read shows.
const textBoxBody = `<w:p w14:paraId="0000000A"><w:r><w:t>Before</w:t></w:r><w:r><w:pict>` +
	`<v:shape xmlns:v="urn:schemas-microsoft-com:vml" style="width:100pt;height:50pt"><v:textbox><w:txbxContent>` +
	`<w:p w14:paraId="0000000B"><w:ins w:id="1" w:author="X" w:date="2020-01-01T00:00:00Z"><w:r><w:t>boxed</w:t></w:r></w:ins></w:p>` +
	`</w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>` +
	`<w:p w14:paraId="0000000F"><w:r><w:t>After</w:t></w:r></w:p>`

// listBody is three paragraphs writeListDocx makes a list, and a plain
// paragraph.
const listBody = `<w:p w14:paraId="00000001"><w:r><w:t>one</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000002"><w:r><w:t>two</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000003"><w:r><w:t>three</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000004"><w:r><w:t>plain</w:t></w:r></w:p>`

// changedIDs returns a result's changed entries in --changed full form
// and its deleted addresses, from the input's units.
func changedOf(t *testing.T, path, mode, opsJSON string) (full []any, deleted []string, bad []string) {
	t.Helper()
	text := opsText(t, path, mode, opsJSON)
	in, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	var before read.Object
	res, err := runText(path, text, Options{View: viewOpt, Input: func(d *model.Document) { before = read.Units(d) }})
	if err != nil {
		t.Fatal(err)
	}
	if res.Outcome == Rejected {
		t.Fatalf("%s %s: %+v", mode, opsJSON, res.Diagnostic)
	}
	out := res.Snapshot
	if out == nil {
		out = in
	}
	full, deleted = ChangedUnits(before, res, false)
	bad, _, _ = resultMismatches(t, in, out, before, res)
	return full, deleted, bad
}

// entryKeys renders changed entries as their ids, each followed by
// "+html" when it has its markup.
func entryKeys(full []any) []string {
	var out []string
	for _, e := range full {
		o, _ := e.(read.Object)
		id, _ := o["id"].(string)
		if _, ok := o["html"]; ok {
			id += "+html"
		}
		out = append(out, id)
	}
	return out
}

// TestChangedHiddenParagraph (ruling B15, R1, R3): accepting a tracked
// change inside a text box lists the text box's paragraph, which read
// does not show, as {"id"} alone, and not the paragraph holding the text
// box, whose read (a placeholder) is the same; in both modes.
func TestChangedHiddenParagraph(t *testing.T) {
	for _, mode := range []string{"direct", "track"} {
		for _, action := range []string{"revision.accept", "revision.reject"} {
			path := writeDocx(t, textBoxBody)
			full, deleted, bad := changedOf(t, path, mode, `[{"op":"`+action+`","all":true}]`)
			if got := entryKeys(full); !slices.Equal(got, []string{"0000000B"}) {
				t.Errorf("%s %s: changed %v, want [0000000B] with no html", mode, action, got)
			}
			if len(deleted) != 0 {
				t.Errorf("%s %s: deleted %v", mode, action, deleted)
			}
			for _, b := range bad {
				t.Errorf("%s %s: %s", mode, action, b)
			}
		}
	}
}

// TestChangedListLabels (R1): taking the first item out of a list changes
// the labels read shows on every item after it, so each is changed; the
// plain paragraph after the list is not.
func TestChangedListLabels(t *testing.T) {
	for _, mode := range []string{"direct", "track"} {
		path := writeListDocx(t)
		full, _, bad := changedOf(t, path, mode, `[{"op":"list.set","at":["00000001"],"remove":true}]`)
		got := entryKeys(full)
		for _, want := range []string{"00000001+html", "00000002+html", "00000003+html"} {
			if !slices.Contains(got, want) {
				t.Errorf("%s: changed %v leaves out %s", mode, got, want)
			}
		}
		if slices.Contains(got, "00000004+html") {
			t.Errorf("%s: changed %v lists the plain paragraph", mode, got)
		}
		for _, b := range bad {
			t.Errorf("%s remove: %s", mode, b)
		}
	}
}

// writeListDocx writes listBody and makes its first three paragraphs a
// decimal list (list.set, committed directly).
func writeListDocx(t *testing.T) string {
	t.Helper()
	path := writeDocx(t, listBody)
	if c := commit(t, path, opsText(t, path, "direct", `[{"op":"list.set","at":["00000001","00000002","00000003"],"format":"decimal"}]`)); c.Outcome != Committed {
		t.Fatalf("list.set: %+v", c.Diagnostic)
	}
	return path
}

// textBoxTables are the corpus documents with a table in a text box
// (read notes it), which the sweep adds to its sample.
var textBoxTables = []string{
	"ooxmlexport/n780563.docx", "ooxmlexport/tblppr-shape.docx", "ooxmlexport/tdf105688.docx", "ooxmlexport/tdf114882.docx",
	"ooxmlexport/tdf119800.docx", "ooxmlexport/tdf137655.docx", "ooxmlexport/tdf138739.docx", "ooxmlexport/tdf164065.docx",
	"ooxmlexport/tdf66039.docx", "ooxmlexport/tdf81345.docx", "ooxmlexport/testWPGtextboxes.docx",
	"ooxmlexport/textbox-rounded-corners.docx", "ooxmlexport/textbox-table.docx", "ooxmlimport/tdf111550.docx",
}

// TestChangedMatchesReadCorpus (DOCX_CORPUS) runs, on 60 corpus
// documents spread over the corpus, those of textBoxTables and those
// whose footnotes or endnotes hold a revision (hasNoteRevisions), a set
// of plans in both modes
// (sweepPlans: paragraph insert, replace, delete and format, list.set,
// text.replace, table, row and cell ops, comment add and delete,
// header.set, section ops, revision accept, reject and convert_to_formatting all), and checks
// each result against read (resultMismatches). Every plan runs through
// runText, so a plan the narrowed comparison judges (ruling
// C-batch3-10) is also judged in full, and the run fails when the two
// differ (Options.crossCheck). It logs the mismatching plans by
// operation, the refusals and the narrowed count, and fails on any
// mismatch.
func TestChangedMatchesReadCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	all := scanCorpus(t, "all", dir, func([]byte) bool { return true })
	slices.Sort(all)
	var pick []string
	if len(all) > 0 {
		step := max(1, len(all)/60)
		for i := 0; i < len(all) && len(pick) < 60; i += step {
			pick = append(pick, all[i])
		}
	}
	for _, name := range textBoxTables {
		if p := filepath.Join(dir, name); !slices.Contains(pick, p) {
			pick = append(pick, p)
		}
	}
	for _, p := range scanCorpus(t, "note revisions", dir, hasNoteRevisions) {
		if !slices.Contains(pick, p) {
			pick = append(pick, p)
		}
	}
	type sweep struct {
		Plans, Refused int
		// Hidden counts the {"id"}-alone entries of changed, Gone the
		// deleted paragraphs read did not show.
		Hidden, Gone int
		// Narrowed counts the plans the narrowed comparison judged.
		Narrowed int
		Bad      map[string][]string
	}
	results := corpustest.Run(t, inputFiles(t, pick), func(t *testing.T, f corpustest.File, o *sweep) {
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := model.OpenDocument(b); err != nil {
			return
		}
		if _, err := read.Read(b, "document", "", read.Options{Equation: viewOpt.Equation}); err != nil {
			return
		}
		o.Bad = map[string][]string{}
		plans := sweepPlans(readDocUnits(t, b))
		for _, name := range slices.Sorted(maps.Keys(plans)) {
			for _, mode := range []string{"direct", "track"} {
				path := laws.Private(t, f.Path)
				bad, hidden, gone, refused, narrowed := checkResult(t, path, opsText(t, path, mode, plans[name]))
				o.Plans++
				o.Hidden += hidden
				o.Gone += gone
				if narrowed {
					o.Narrowed++
				}
				if refused != "" {
					o.Refused++
					continue
				}
				if len(bad) > 0 {
					o.Bad[mode+" "+name] = bad
				}
			}
		}
	})
	plans, refused, mismatched, hidden, gone, narrowed := 0, 0, 0, 0, 0, 0
	byOp := map[string]int{}
	for _, r := range results {
		plans += r.Value.Plans
		refused += r.Value.Refused
		hidden += r.Value.Hidden
		gone += r.Value.Gone
		narrowed += r.Value.Narrowed
		for _, k := range slices.Sorted(maps.Keys(r.Value.Bad)) {
			mismatched++
			byOp[k]++
			bad := r.Value.Bad[k]
			t.Errorf("%s: %s: %d mismatches, first: %s", r.Name, k, len(bad), strings.Join(bad[:min(3, len(bad))], "; "))
		}
	}
	t.Logf("%d documents, %d plans (%d refused, %d judged by the narrowed comparison and checked against the full one), %d mismatching; changed paragraphs read does not show: %d, deleted: %d", len(results), plans, refused, narrowed, mismatched, hidden, gone)
	for _, k := range slices.Sorted(maps.Keys(byOp)) {
		t.Logf("  %4d %s", byOp[k], k)
	}
}

// hasNoteRevisions reports whether the footnotes or endnotes part of the
// document b holds an insertion or a deletion (ruling B32: the sweep's
// revision plans settle and convert them).
func hasNoteRevisions(b []byte) bool {
	d, err := model.OpenDocument(b)
	if err != nil {
		return false
	}
	for _, name := range []string{"footnotes.xml", "endnotes.xml"} {
		x, ok := d.Pkg.Get(d.Pkg.SiblingPart(name))
		if ok && (bytes.Contains(x, []byte("<w:ins ")) || bytes.Contains(x, []byte("<w:del "))) {
			return true
		}
	}
	return false
}
