package apply

import (
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// Ruling B39 (T37 C3): revision:N names the revision whose file id is N
// in the body, then the headers and footers the sections use, then the
// footnotes and endnotes read shows; one in a note read does not show is
// refused (operation_failed). A revision whose id an earlier listed one
// holds is revision:N~k (ruling B46).

// listedRevisionIDs returns the numbers of read --kind revisions of the
// document at path, in list order.
func listedRevisionIDs(t *testing.T, path string) []string {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	r, err := read.Read(b, "revisions", "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	var out []string
	for _, e := range r.Value["revisions"].([]any) {
		id, _ := e.(read.Object)["id"].(string)
		out = append(out, strings.TrimPrefix(id, "revision:"))
	}
	return out
}

// corpusSample returns the corpus document rel under DOCX_CORPUS,
// skipping when the variable is unset; a missing file fails.
func corpusSample(t *testing.T, rel string) string {
	t.Helper()
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	in := filepath.Join(dir, rel)
	if _, err := os.Stat(in); err != nil {
		t.Fatal(err)
	}
	return in
}

// changedIDsOf returns the ids of changed for opsJSON in mode on path
// (a preview), failing on any disagreement with read.
func changedIDsOf(t *testing.T, path, mode, opsJSON string) []string {
	t.Helper()
	full, _, bad := changedOf(t, path, mode, opsJSON)
	for _, b := range bad {
		t.Errorf("%s: %s", opsJSON, b)
	}
	out := []string{}
	for _, e := range full {
		id, _ := e.(read.Object)["id"].(string)
		out = append(out, id)
	}
	return out
}

// addressRow is one operation row of the T37 design (X1 to X10): a plan
// on a corpus sample, the substrings of the input markup it changes
// (applied in order to the input's markup, which must then equal the
// output's), changed, parts and the revision numbers listed after.
type addressRow struct {
	name, file, ops string
	subs            [][2]string
	changed, parts  []string
	list            []string
}

const (
	tdf121784 = "ooxmlexport/tdf121784.docx"
	tdf107969 = "ooxmlexport/tdf107969.docx"
	tdf141660 = "ooxmlexport/tdf141660.docx"
	footnotes = "/word/footnotes.xml"
	endnotes  = "/word/endnotes.xml"
	timesSpan = `<span style="font-family:Times New Roman;">`
)

// addressRows are the design's rows X1 to X6b, X9 and X10.
func addressRows() []addressRow {
	tabFootnote := `<span data-tab="true">` + "\t" + `</span>footnote`
	fn3 := `<p data-style="Lbjegyzetszveg" data-break-del="4">`
	fn3Body := `<del data-revision="5" data-author="AP"><opaque data-kind="note-mark"></opaque> <span style="font-family:Verdana;">Aug.</span></del></p>`
	fn4 := `<opaque data-ref="opaque:4" data-kind="note-mark"></opaque> <span style="font-family:Verdana;">Footnote</span>`
	return []addressRow{
		{"X1", tdf121784, atRevision("accept", "3"),
			[][2]string{{`<ins data-revision="3" data-author="User2 ">` + tabFootnote + `</ins>`, tabFootnote}},
			[]string{"692ABC33"}, []string{footnotes}, []string{"0", "1", "2", "4", "5"}},
		{"X2", tdf121784, atRevision("reject", "5"),
			[][2]string{{`<ins data-revision="5" data-author="User2 "><span data-tab="true">` + "\t" + `</span>endnote</ins></p>`, `</p>`}},
			[]string{"687FCC21"}, []string{endnotes}, []string{"0", "1", "2", "3", "4"}},
		{"X3", tdf121784, atRevision("convert_to_formatting", "3"),
			[][2]string{{`<ins data-revision="3" data-author="User2 ">` + tabFootnote + `</ins>`, `<u>` + tabFootnote + `</u>`}},
			[]string{"692ABC33"}, []string{footnotes}, []string{"0", "1", "2", "4", "5"}},
		{"X4", tdf107969, atRevision("accept", "4"),
			[][2]string{{`<ins data-revision="4" data-author="Ooker">` + timesSpan + `Momen </span></ins>` + timesSpan + `động lượng”, (`,
				timesSpan + `Momen động lượng”, (`}},
			[]string{"6600DD8B"}, []string{footnotes}, []string{"1", "2", "3", "5", "6"}},
		{"X5", tdf107969, atRevision("accept", "6"),
			[][2]string{{`<del data-revision="6" data-author="Ooker"><span data-image-unavailable="true" data-image-rid="rId2" data-image-part="word/media/image1.emf" data-image-width="69" data-image-height="37">[Image]</span></del></p>`, `</p>`}},
			[]string{"143CA1B1"}, []string{footnotes}, []string{"1", "2", "3", "4", "5"}},
		{"X6", tdf107969, atRevision("reject", "1"),
			[][2]string{{`<p id="6600DD8B" data-style="FootnoteText" data-break-del="1" `, `<p id="6600DD8B" data-style="FootnoteText" `}},
			[]string{"6600DD8B"}, []string{footnotes}, []string{"2", "3", "4", "5", "6"}},
		{"X6b", tdf107969, atRevision("reject", "2"),
			[][2]string{{`<del data-revision="2" data-author="Ooker">` + timesSpan + ` Tham khảo</span></del>` + timesSpan + ` “`,
				timesSpan + ` Tham khảo “`}},
			[]string{"6600DD8B"}, []string{footnotes}, []string{"1", "3", "4", "5", "6"}},
		{"X9", tdf141660, atRevision("reject", "5"),
			[][2]string{
				{fn4, strings.Replace(fn4, "opaque:4", "opaque:5", 1)},
				{fn3 + fn3Body, fn3 + `<opaque data-ref="opaque:4" data-kind="note-mark"></opaque> <span style="font-family:Verdana;">Aug.</span></p>`},
			},
			[]string{"64DE79F8"}, []string{footnotes}, []string{"0", "2", "3", "4"}},
		{"X10", tdf141660, atRevision("accept", "5"),
			[][2]string{{fn3 + fn3Body, fn3 + `</p>`}},
			[]string{"64DE79F8"}, []string{footnotes}, []string{"0", "2", "3", "4"}},
	}
}

// sortedNumbers returns the revision numbers ids in numeric order (the
// design's rows give the numbers listed after, not the list order).
func sortedNumbers(ids []string) []string {
	out := slices.Clone(ids)
	slices.SortFunc(out, func(a, b string) int {
		if len(a) != len(b) {
			return len(a) - len(b)
		}
		return strings.Compare(a, b)
	})
	return out
}

// idRepairAttr matches a stored paragraph id attribute.
var idRepairAttr = regexp.MustCompile(` w14:(?:paraId|textId)="[0-9A-Fa-f]*"`)

// withoutIDRepairs returns parts without the main document when the save
// changed it only by storing paragraph ids (the input needs id repairs,
// which every save writes; read's id_repairs_needed), comparing the
// input bytes in with the document at path.
func withoutIDRepairs(t *testing.T, in []byte, path string, parts []string) []string {
	t.Helper()
	const main = "/word/document.xml"
	if !slices.Contains(parts, main) {
		return parts
	}
	was := string(zipEntries(t, in)["word/document.xml"])
	now := partXML(t, path, "word/document.xml")
	if was == now || idRepairAttr.ReplaceAllString(was, "") != idRepairAttr.ReplaceAllString(now, "") {
		return parts
	}
	return slices.DeleteFunc(slices.Clone(parts), func(p string) bool { return p == main })
}

// substitute applies subs in order to s, each to its one occurrence;
// the test fails when s does not hold one exactly once.
func substitute(t *testing.T, s string, subs [][2]string) string {
	t.Helper()
	for _, sub := range subs {
		if n := strings.Count(s, sub[0]); n != 1 {
			t.Fatalf("%q occurs %d times in the input markup", sub[0], n)
		}
		s = strings.Replace(s, sub[0], sub[1], 1)
	}
	return s
}

// TestRevisionAddressInNotes (T37 rows X1 to X6b, X9, X10 and X8,
// DOCX_CORPUS): a revision address resolves in the notes read shows; the
// output's markup is the input's with the row's substrings changed,
// changed and parts are the row's, the list after is the row's, and
// track mode (author T37) writes the same bytes as direct mode.
func TestRevisionAddressInNotes(t *testing.T) {
	for _, row := range addressRows() {
		t.Run(row.name, func(t *testing.T) {
			in := corpusSample(t, row.file)
			path := laws.Private(t, in)
			inBytes := mustRead(t, path)
			want := substitute(t, readMarkup(t, path), row.subs)
			if got := changedIDsOf(t, path, "direct", row.ops); !slices.Equal(got, row.changed) {
				t.Errorf("changed %v, want %v", got, row.changed)
			}
			r := commit(t, path, opsText(t, path, "direct", row.ops))
			if r.Outcome != Committed {
				t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
			}
			if got := withoutIDRepairs(t, inBytes, path, r.Parts); !slices.Equal(got, row.parts) {
				t.Errorf("parts %v, want %v (and the main document only for its id repairs)", r.Parts, row.parts)
			}
			if got := readMarkup(t, path); got != want {
				t.Errorf("markup after %s is not the input's with the row's change:\n got %s\nwant %s", row.ops, got, want)
			}
			if got := sortedNumbers(listedRevisionIDs(t, path)); !slices.Equal(got, row.list) {
				t.Errorf("list after %v, want %v", got, row.list)
			}
			// X8: revision operations write no revision, so track mode
			// gives direct mode's bytes.
			tracked := laws.Private(t, in)
			trackAs(t, tracked, "T37", row.ops)
			if !slices.Equal(mustRead(t, tracked), mustRead(t, path)) {
				t.Error("track mode output differs from direct mode's")
			}
		})
	}
}

// refusedAt runs opsJSON in mode on a copy of in and returns its refusal,
// failing when the plan commits; the copy must be byte-unchanged.
func refusedAt(t *testing.T, in, mode, opsJSON string) *Diagnostic {
	t.Helper()
	path := laws.Private(t, in)
	before := mustRead(t, path)
	err := runPlan(path, path+".out", mode, opsJSON)
	var r refusal
	if !errors.As(err, &r) {
		t.Fatalf("%s: %v, want a refusal", opsJSON, err)
	}
	if !slices.Equal(mustRead(t, path), before) {
		t.Errorf("%s: the input changed", opsJSON)
	}
	if _, err := os.Stat(path + ".out"); err == nil && !slices.Equal(mustRead(t, path+".out"), before) {
		t.Errorf("%s: a refused plan wrote its output", opsJSON)
	}
	return r.d
}

// TestRevisionAddressSequence (T37 rows X11, X12, X13, X15, atomicity and
// identity, DOCX_CORPUS): resolution follows the working document, so a
// note whose only reference an earlier operation deleted is no longer
// shown; the plans that settle in another order commit; an unknown id is
// not_found; settling two adjacent note insertions equals accept all on
// that note; a plan failing after a note settle writes nothing; and a
// settled revision is gone for a later operation.
func TestRevisionAddressSequence(t *testing.T) {
	t141660 := corpusSample(t, tdf141660)
	t121784 := corpusSample(t, tdf121784)
	plan := func(a, b string) string { return "[" + strings.Trim(a, "[]") + "," + strings.Trim(b, "[]") + "]" }
	for _, mode := range []string{"direct", "track"} {
		// X11: accepting body del 3 deletes footnote 3's only reference.
		if d := refusedAt(t, t141660, mode, plan(atRevision("accept", "3"), atRevision("accept", "5"))); d.Code != "operation_failed" || d.Path != "ops[1].at" {
			t.Errorf("%s X11: %s at %s (%s), want operation_failed at ops[1].at", mode, d.Code, d.Path, d.Message)
		}
		// X13: an id no story holds.
		for _, f := range []string{t141660, t121784, corpusSample(t, tdf107969)} {
			if d := refusedAt(t, f, mode, atRevision("accept", "99")); d.Code != "not_found" || d.Path != "ops[0].at" {
				t.Errorf("%s X13 %s: %s at %s, want not_found at ops[0].at", mode, filepath.Base(f), d.Code, d.Path)
			}
		}
		// Atomicity: a plan failing after a note settle writes nothing.
		if d := refusedAt(t, t121784, mode, plan(atRevision("accept", "3"), atRevision("accept", "99"))); d.Code != "not_found" || d.Path != "ops[1].at" {
			t.Errorf("%s atomicity: %s at %s, want not_found at ops[1].at", mode, d.Code, d.Path)
		}
		// Identity: the settled revision is gone.
		if d := refusedAt(t, t121784, mode, plan(atRevision("accept", "3"), atRevision("accept", "3"))); d.Code != "not_found" || d.Path != "ops[1].at" {
			t.Errorf("%s identity: %s at %s, want not_found at ops[1].at", mode, d.Code, d.Path)
		}
	}
	// X12: the other order commits and equals X10 then accept revision:3.
	one := laws.Private(t, t141660)
	if r := commit(t, one, opsText(t, one, "direct", plan(atRevision("accept", "5"), atRevision("accept", "3")))); r.Outcome != Committed {
		t.Fatalf("X12: %s %+v", r.Outcome, r.Diagnostic)
	}
	two := laws.Private(t, t141660)
	for _, id := range []string{"5", "3"} {
		if r := commit(t, two, opsText(t, two, "direct", atRevision("accept", id))); r.Outcome != Committed {
			t.Fatalf("X12 accept %s: %s %+v", id, r.Outcome, r.Diagnostic)
		}
	}
	if a, b := readMarkup(t, one), readMarkup(t, two); a != b {
		t.Errorf("X12: one plan\n%s\ntwo plans\n%s", a, b)
	}
	// X15: footnote 2's two insertions, one at a time.
	seq := laws.Private(t, t121784)
	before := readMarkup(t, seq)
	ops15 := plan(atRevision("accept", "2"), atRevision("accept", "3"))
	if got := changedIDsOf(t, seq, "direct", ops15); !slices.Equal(got, []string{"692ABC33"}) {
		t.Errorf("X15: changed %v, want [692ABC33]", got)
	}
	if r := commit(t, seq, opsText(t, seq, "direct", ops15)); r.Outcome != Committed {
		t.Fatalf("X15: %s %+v", r.Outcome, r.Diagnostic)
	}
	all := laws.Private(t, t121784)
	if r := commit(t, all, opsText(t, all, "direct", revisionOps["accept"])); r.Outcome != Committed {
		t.Fatalf("accept all: %s %+v", r.Outcome, r.Diagnostic)
	}
	after := readMarkup(t, seq)
	footnote2 := regexp.MustCompile(`<div data-note-body="footnote" data-note-id="2">.*?</div>`)
	if got, want := footnote2.FindString(after), footnote2.FindString(readMarkup(t, all)); got != want || got == "" {
		t.Errorf("X15: footnote 2\n%s\nwant accept all's\n%s", got, want)
	}
	outside := func(s string) string { return footnote2.ReplaceAllString(s, "") }
	if outside(after) != outside(before) {
		t.Errorf("X15: the body or the endnote changed:\n%s\nwas\n%s", after, before)
	}
	if got := listedRevisionIDs(t, seq); !slices.Equal(got, []string{"0", "1", "4", "5"}) {
		t.Errorf("X15: list after %v, want [0 1 4 5]", got)
	}
}

// collidingNotesPackage writes a document whose note revisions repeat ids
// other stories hold (ruling B46) and returns its path: the body holds
// w:ins 1, the header w:del 9; footnote 1 w:ins 1 and w:ins 20;
// footnote 2 a deleted paragraph mark 9 and a w:rPrChange 20; footnote
// 3, which nothing references, w:ins 30 and w:ins 7; footnote 4 w:ins
// 30 and w:ins 41; endnote 1 w:del 41 and w:del 50.
func collidingNotesPackage(t *testing.T) string {
	t.Helper()
	const head = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n"
	const who = ` w:author="A" w:date="2020-01-01T00:00:00Z"`
	tracked := map[string]string{"ins": "t", "del": "delText"}
	mark := func(tag, id, text string) string {
		leaf := tracked[tag]
		return `<w:` + tag + ` w:id="` + id + `"` + who + `><w:r><w:` + leaf + ` xml:space="preserve">` + text + `</w:` + leaf + `></w:r></w:` + tag + `>`
	}
	para := func(ref, inner string) string { return `<w:p><w:r><w:` + ref + `/></w:r>` + inner + `</w:p>` }
	members := []opc.ZipMember{
		{Name: "[Content_Types].xml", Body: head + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/><Default Extension="xml" ContentType="application/xml"/>` +
			`<Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/>` +
			`<Override PartName="/word/header1.xml" ContentType="` + ctypes.CTWordprocessingmlHeader + `"/>` +
			`<Override PartName="/word/footnotes.xml" ContentType="` + ctypes.CTWordprocessingmlFootnotes + `"/>` +
			`<Override PartName="/word/endnotes.xml" ContentType="` + ctypes.CTWordprocessingmlEndnotes + `"/></Types>`},
		{Name: "_rels/.rels", Body: head + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="word/document.xml"/></Relationships>`},
		{Name: "word/_rels/document.xml.rels", Body: head + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rIdF" Type="` + ctypes.RelFootnotes + `" Target="footnotes.xml"/>` +
			`<Relationship Id="rIdE" Type="` + ctypes.RelEndnotes + `" Target="endnotes.xml"/>` +
			`<Relationship Id="rIdH" Type="` + ctypes.RelHeader + `" Target="header1.xml"/></Relationships>`},
		{Name: "word/document.xml", Body: head + `<w:document` + nsDecl + ` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>` +
			`<w:p w14:paraId="0000B001">` + mark("ins", "1", "Body") + `<w:r><w:footnoteReference w:id="1"/></w:r><w:r><w:footnoteReference w:id="2"/></w:r>` +
			`<w:r><w:footnoteReference w:id="4"/></w:r><w:r><w:endnoteReference w:id="1"/></w:r></w:p>` +
			`<w:sectPr><w:headerReference w:type="default" r:id="rIdH"/></w:sectPr></w:body></w:document>`},
		{Name: "word/header1.xml", Body: head + `<w:hdr` + nsDecl + `><w:p>` + mark("del", "9", "Head") + `</w:p></w:hdr>`},
		{Name: "word/footnotes.xml", Body: head + `<w:footnotes` + nsDecl + `>` +
			`<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>` +
			`<w:footnote w:id="1">` + para("footnoteRef", mark("ins", "1", " One")+mark("ins", "20", " Twenty")) + `</w:footnote>` +
			`<w:footnote w:id="2"><w:p><w:pPr><w:rPr><w:del w:id="9"` + who + `/></w:rPr></w:pPr><w:r><w:footnoteRef/></w:r>` +
			`<w:r><w:rPr><w:b/><w:rPrChange w:id="20"` + who + `><w:rPr/></w:rPrChange></w:rPr><w:t xml:space="preserve"> Bold</w:t></w:r></w:p>` +
			`<w:p><w:r><w:t>Next</w:t></w:r></w:p></w:footnote>` +
			`<w:footnote w:id="3">` + para("footnoteRef", mark("ins", "30", " Unshown")+mark("ins", "7", " Seven")) + `</w:footnote>` +
			`<w:footnote w:id="4">` + para("footnoteRef", mark("ins", "30", " Thirty")+mark("ins", "41", " FortyOne")) + `</w:footnote>` +
			`</w:footnotes>`},
		{Name: "word/endnotes.xml", Body: head + `<w:endnotes` + nsDecl + `>` +
			`<w:endnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:endnote>` +
			`<w:endnote w:id="1">` + para("endnoteRef", mark("del", "41", " Gone")+mark("del", "50", " Fifty")) + `</w:endnote>` +
			`</w:endnotes>`},
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "colliding.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// TestRevisionAddressCollisions (T37 C3 with ruling B46, and row X14):
// on a built document, revision:N settles or converts the first listed
// revision with id N, revision:N~k the kth (a note revision whose id an
// earlier story holds), never one in a note nothing references (it is
// not listed and does not count); an id only an unshown note holds is
// operation_failed, and all still settles that note.
func TestRevisionAddressCollisions(t *testing.T) {
	src := collidingNotesPackage(t)
	for _, c := range []struct {
		op, id string
		// gone is the text whose revision the operation settled; kept
		// the texts whose revisions with the same id stay.
		gone string
		kept []string
		part string
	}{
		{"accept", "1", ">Body<", []string{" One"}, "/word/document.xml"},
		{"accept", "20", " Twenty", []string{" Bold"}, footnotes},
		{"reject", "30", " Thirty", []string{" Unshown"}, footnotes},
		{"accept", "41", " FortyOne", []string{" Gone"}, footnotes},
		{"convert_to_formatting", "1", ">Body<", []string{" One"}, "/word/document.xml"},
		{"convert_to_formatting", "20", " Twenty", []string{" Bold"}, footnotes},
		{"convert_to_formatting", "41", " FortyOne", []string{" Gone"}, footnotes},
		{"reject", "50", " Fifty", nil, endnotes},
	} {
		label := c.op + " revision:" + c.id
		path := laws.Private(t, src)
		r := commit(t, path, opsText(t, path, "direct", atRevision(c.op, c.id)))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", label, r.Outcome, r.Diagnostic)
		}
		if !slices.Equal(r.Parts, []string{c.part}) {
			t.Errorf("%s: parts %v, want [%s]", label, r.Parts, c.part)
		}
		xml := ""
		for _, part := range []string{"word/document.xml", "word/footnotes.xml", "word/endnotes.xml"} {
			xml += partXML(t, path, part)
		}
		rev := regexp.MustCompile(`<w:(ins|del|rPrChange) w:id="` + c.id + `"[^>]*>(?:<w:r><w:(?:t|delText) xml:space="preserve">([^<]*))?`)
		var left []string
		for _, m := range rev.FindAllStringSubmatch(xml, -1) {
			left = append(left, m[2])
		}
		if slices.ContainsFunc(left, func(s string) bool { return strings.Contains(">"+s+"<", c.gone) }) {
			t.Errorf("%s: the revision on %q is still there (%q)", label, c.gone, left)
		}
		for _, k := range c.kept {
			k = strings.TrimSpace(k)
			if k == "Bold" {
				if !strings.Contains(xml, `<w:rPrChange w:id="20"`) {
					t.Errorf("%s: footnote 2's w:rPrChange 20 was settled", label)
				}
				continue
			}
			if !slices.ContainsFunc(left, func(s string) bool { return strings.TrimSpace(s) == k }) {
				t.Errorf("%s: the revision on %q was settled too (left %q)", label, k, left)
			}
		}
	}
	for _, c := range []struct {
		op, at, part string
		gone, kept   string // the stored revision the op settles, and the one with its id that stays
	}{
		{"accept", "1~2", footnotes, `<w:ins w:id="1" w:author="A" w:date="2020-01-01T00:00:00Z"><w:r><w:t xml:space="preserve"> One`, `<w:t xml:space="preserve">Body`},
		{"convert_to_formatting", "1~2", footnotes, `<w:ins w:id="1" w:author="A" w:date="2020-01-01T00:00:00Z"><w:r><w:t xml:space="preserve"> One`, `<w:t xml:space="preserve">Body`},
		{"reject", "9~2", footnotes, `<w:rPr><w:del w:id="9"`, `<w:p><w:del w:id="9"`},
		{"accept", "20~2", footnotes, `<w:rPrChange w:id="20"`, `<w:ins w:id="20"`},
		{"accept", "41~2", endnotes, `<w:del w:id="41"`, `<w:ins w:id="41"`},
	} {
		label := c.op + " revision:" + c.at
		path := laws.Private(t, src)
		r := commit(t, path, opsText(t, path, "direct", atRevision(c.op, c.at)))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", label, r.Outcome, r.Diagnostic)
		}
		if !slices.Equal(r.Parts, []string{c.part}) {
			t.Errorf("%s: parts %v, want [%s]", label, r.Parts, c.part)
		}
		xml := ""
		for _, part := range []string{"word/document.xml", "word/header1.xml", "word/footnotes.xml", "word/endnotes.xml"} {
			xml += partXML(t, path, part)
		}
		if strings.Contains(xml, c.gone) {
			t.Errorf("%s: %s is still there", label, c.gone)
		}
		if !strings.Contains(xml, c.kept) {
			t.Errorf("%s: %s was settled too", label, c.kept)
		}
	}
	// The unshown footnote 3's w:ins 30 is not listed, so footnote 4's
	// is revision:30 and there is no revision:30~2.
	if d := refusedAt(t, src, "direct", atRevision("accept", "30~2")); d.Code != "not_found" || d.Path != "ops[0].at" {
		t.Errorf("accept revision:30~2: %s at %s (%s), want not_found", d.Code, d.Path, d.Message)
	}
	// X14: an id only the unreferenced footnote 3 holds.
	for _, op := range []string{"accept", "reject", "convert_to_formatting"} {
		for _, mode := range []string{"direct", "track"} {
			d := refusedAt(t, src, mode, atRevision(op, "7"))
			if d.Code != "operation_failed" || d.Path != "ops[0].at" || !strings.Contains(d.Message, "read does not show") {
				t.Errorf("%s %s revision:7: %s at %s (%s), want operation_failed at ops[0].at", mode, op, d.Code, d.Path, d.Message)
			}
		}
	}
	path := laws.Private(t, src)
	if got := changedIDsOf(t, path, "direct", revisionOps["accept"]); !slices.Contains(got, "0000B001") || slices.Contains(got, "") {
		t.Errorf("accept all: changed %v", got)
	}
	r := commit(t, path, opsText(t, path, "direct", revisionOps["accept"]))
	if r.Outcome != Committed || !slices.Contains(r.Parts, footnotes) {
		t.Fatalf("accept all: %s %v %+v", r.Outcome, r.Parts, r.Diagnostic)
	}
	if strings.Contains(partXML(t, path, "word/footnotes.xml"), `w:id="7"`) {
		t.Error("accept all left footnote 3's insertion")
	}
}
