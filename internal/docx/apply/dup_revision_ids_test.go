package apply

import (
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// An address names one thing (docs/contract.md, section 6; ruling B46).
// A revision id stored more than once is addressed as a repeated
// paragraph id is: `revision:N` is the first revision read --kind
// revisions lists with id N, `revision:N~2` the second, and so on, in
// list order across the stories (the body, the headers and footers the
// sections use, then the notes read shows). `~k` is positional: it is
// resolved against the document as it stands when the op runs.

// revisionActions are the three revision operations by name.
var revisionActions = []string{"accept", "reject", "convert_to_formatting"}

// atRevision is the plan of the revision operation action at revision:id.
func atRevision(action, id string) string {
	return `[{"op":"revision.` + action + `","at":"revision:` + id + `"}]`
}

// insertion is a tracked insertion of text by X with w:id id.
func insertion(id, text string) string {
	return `<w:ins w:id="` + id + `" w:author="X" w:date="2020-01-01T00:00:00Z"><w:r><w:t>` + text + `</w:t></w:r></w:ins>`
}

// dupRevisionDoc writes a document of three paragraphs whose first two
// each end in an insertion with id 5 (alpha, beta) and whose third ends
// in one with id 6 (gamma).
func dupRevisionDoc(t *testing.T) string {
	t.Helper()
	para := func(id, text string) string {
		return `<w:p><w:r><w:t xml:space="preserve">Text </w:t></w:r>` + insertion(id, text) + `</w:p>`
	}
	return writeDocx(t, para("5", "alpha")+para("5", "beta")+para("6", "gamma"))
}

// trackedWords returns which of words are still inside a tracked
// insertion in the main document at path.
func trackedWords(t *testing.T, path string, words ...string) []string {
	t.Helper()
	x := mainXML(t, path)
	var out []string
	for _, w := range words {
		if strings.Contains(x, `<w:t>`+w+`</w:t></w:r></w:ins>`) {
			out = append(out, w)
		}
	}
	return out
}

// TestDuplicateRevisionIDsInOneStory (ruling B46): the body holds id 5
// twice, so read lists revision:5 and revision:5~2; each settles or
// converts its own revision alone in all three operations and both
// modes, revision:6 gamma alone, and revision:5~3 is not_found.
func TestDuplicateRevisionIDsInOneStory(t *testing.T) {
	in := dupRevisionDoc(t)
	if got := listedRevisionIDs(t, in); !slices.Equal(got, []string{"5", "5~2", "6"}) {
		t.Fatalf("list %v, want [5 5~2 6]", got)
	}
	for _, action := range revisionActions {
		for _, mode := range []string{laws.Direct, laws.Track} {
			for _, c := range []struct{ at, word string }{{"5", "alpha"}, {"5~2", "beta"}, {"6", "gamma"}} {
				out := filepath.Join(t.TempDir(), "out.docx")
				if err := runPlan(laws.Private(t, in), out, mode, atRevision(action, c.at)); err != nil {
					t.Fatalf("%s %s revision:%s: %v", mode, action, c.at, err)
				}
				want := slices.DeleteFunc([]string{"alpha", "beta", "gamma"}, func(w string) bool { return w == c.word })
				if got := trackedWords(t, out, "alpha", "beta", "gamma"); !slices.Equal(got, want) {
					t.Errorf("%s %s revision:%s: still tracked %v, want %v", mode, action, c.at, got, want)
				}
				if kept := action != "reject"; strings.Contains(mainXML(t, out), c.word) != kept {
					t.Errorf("%s %s revision:%s: %s present %v, want %v", mode, action, c.at, c.word, !kept, kept)
				}
			}
			if d := refusedAt(t, in, mode, atRevision(action, "5~3")); d.Code != "not_found" || d.Path != "ops[0].at" {
				t.Errorf("%s %s revision:5~3: %s at %s (%s), want not_found at ops[0].at", mode, action, d.Code, d.Path, d.Message)
			}
		}
	}
}

// TestRevisionAddressTildeForm: revision:N~k takes k from 2 without a
// leading zero, as a repeated paragraph id does; any other form is
// invalid_operation at the field, as a malformed paragraph address is
// (5596cfd, contract section 6), found before the document is read.
func TestRevisionAddressTildeForm(t *testing.T) {
	in := dupRevisionDoc(t)
	for _, at := range []string{"5~1", "5~0", "5~02", "5~", "~2", "5~2~2", "5~x"} {
		d := refusedAt(t, in, laws.Direct, atRevision("accept", at))
		if d.Code != "invalid_operation" || d.Path != "ops[0].at" {
			t.Errorf("revision:%s: %s at %s (%s), want invalid_operation at ops[0].at", at, d.Code, d.Path, d.Message)
		}
	}
	if d := refusedAt(t, in, laws.Direct, atRevision("accept", "0~9")); d.Code != "not_found" {
		t.Errorf("revision:0~9: %s (%s), want not_found", d.Code, d.Message)
	}
}

// TestDuplicateRevisionIDsPositional (ruling B46, docs/contract.md
// section 6: `~n` is positional): within one plan each address resolves
// against the document as the op finds it, so accepting revision:5 twice
// accepts alpha then beta (beta was revision:5~2 and is revision:5 once
// alpha is gone), and the next read lists beta as revision:5; accepting
// revision:5~2 twice refuses the second (not_found) and writes nothing.
func TestDuplicateRevisionIDsPositional(t *testing.T) {
	in := dupRevisionDoc(t)
	path := laws.Private(t, in)
	if r := commit(t, path, opsText(t, path, laws.Direct, atRevision("accept", "5"))); r.Outcome != Committed {
		t.Fatalf("accept revision:5: %s %+v", r.Outcome, r.Diagnostic)
	}
	if got := listedRevisionIDs(t, path); !slices.Equal(got, []string{"5", "6"}) {
		t.Errorf("list after accepting revision:5: %v, want [5 6] (beta, was 5~2, is 5)", got)
	}
	twice := `[{"op":"revision.accept","at":"revision:5"},{"op":"revision.accept","at":"revision:5"}]`
	out := filepath.Join(t.TempDir(), "out.docx")
	if err := runPlan(laws.Private(t, in), out, laws.Direct, twice); err != nil {
		t.Fatal(err)
	}
	if got := trackedWords(t, out, "alpha", "beta", "gamma"); !slices.Equal(got, []string{"gamma"}) {
		t.Errorf("accept revision:5 twice: still tracked %v, want [gamma]", got)
	}
	d := refusedAt(t, in, laws.Direct, `[{"op":"revision.accept","at":"revision:5~2"},{"op":"revision.accept","at":"revision:5~2"}]`)
	if d.Code != "not_found" || d.Path != "ops[1].at" {
		t.Errorf("accept revision:5~2 twice: %s at %s (%s), want not_found at ops[1].at", d.Code, d.Path, d.Message)
	}
}

// TestDuplicateRevisionIDsNewRevisions (ruling B46 with T37 Rule A): a
// revision a plan writes into a document whose id 5 repeats takes an id
// above every story's, so it is listed without "~".
func TestDuplicateRevisionIDsNewRevisions(t *testing.T) {
	path := laws.Private(t, dupRevisionDoc(t))
	first := bodyParagraphIDs(t, path)[0]
	trackAs(t, path, "T44", `[{"op":"text.replace","at":"`+first+`","select":"Text","with":"Txt"}]`)
	if got := listedRevisionIDs(t, path); !slices.Equal(got, []string{"7", "8", "5", "5~2", "6"}) {
		t.Errorf("list after a tracked edit: %v, want [7 8 5 5~2 6]", got)
	}
}

// TestDuplicateRevisionIDsBodyAndHeader (ruling B46 (3)): an id the
// body and a header both hold is the body's revision:5 and the header's
// revision:5~2 (list order), each settled or converted alone.
func TestDuplicateRevisionIDsBodyAndHeader(t *testing.T) {
	in, _, _ := revisionIDsDoc(t, true, "5")
	if got := listedRevisionIDs(t, in); !slices.Equal(got, []string{"5", "5~2"}) {
		t.Fatalf("list %v, want [5 5~2]", got)
	}
	for _, action := range revisionActions {
		for _, c := range []struct{ at, settled, kept string }{{"5", "word/document.xml", "word/header1.xml"}, {"5~2", "word/header1.xml", "word/document.xml"}} {
			out := filepath.Join(t.TempDir(), "out.docx")
			if err := runPlan(laws.Private(t, in), out, laws.Direct, atRevision(action, c.at)); err != nil {
				t.Fatalf("%s revision:%s: %v", action, c.at, err)
			}
			if strings.Contains(partXML(t, out, c.settled), `<w:ins w:id="5"`) {
				t.Errorf("%s revision:%s left the insertion in %s", action, c.at, c.settled)
			}
			if !strings.Contains(partXML(t, out, c.kept), `<w:ins w:id="5"`) {
				t.Errorf("%s revision:%s settled the insertion in %s too", action, c.at, c.kept)
			}
		}
	}
}

// TestDuplicateRevisionIDsBodyAndNote (ruling B46): an id the body and a
// shown footnote both hold is the body's revision:5 and the footnote's
// revision:5~2; each operation settles or converts the one named and
// leaves the other's insertion as it was.
func TestDuplicateRevisionIDsBodyAndNote(t *testing.T) {
	src := multiParagraphNotes(t)
	entries := zipEntries(t, mustRead(t, src))
	notes := mustReplace(t, string(entries["word/footnotes.xml"]), `<w:t>Second footnote paragraph here.</w:t></w:r>`,
		`<w:t>Second footnote paragraph here.</w:t></w:r>`+insertion("5", " Noted."))
	in := withPart(t, src, t.TempDir(), "word/footnotes.xml", notes)
	doc := mustReplace(t, string(zipEntries(t, mustRead(t, in))["word/document.xml"]), `<w:t>Body text</w:t></w:r>`,
		`<w:t>Body text</w:t></w:r>`+insertion("5", " Added"))
	in = withPart(t, in, t.TempDir(), "word/document.xml", doc)
	if got := listedRevisionIDs(t, in); !slices.Equal(got, []string{"5", "5~2"}) {
		t.Fatalf("list %v, want [5 5~2]", got)
	}
	for _, action := range revisionActions {
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(laws.Private(t, in), out, laws.Direct, atRevision(action, "5")); err != nil {
			t.Fatalf("%s revision:5: %v", action, err)
		}
		if strings.Contains(mainXML(t, out), `<w:ins w:id="5"`) {
			t.Errorf("%s revision:5 left the body's insertion", action)
		}
		if got := string(zipEntries(t, mustRead(t, out))["word/footnotes.xml"]); got != notes {
			t.Errorf("%s revision:5 changed the footnotes", action)
		}
		out = filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(laws.Private(t, in), out, laws.Direct, atRevision(action, "5~2")); err != nil {
			t.Fatalf("%s revision:5~2: %v", action, err)
		}
		if !strings.Contains(mainXML(t, out), `<w:ins w:id="5"`) {
			t.Errorf("%s revision:5~2 settled the body's insertion", action)
		}
		if strings.Contains(partXML(t, out, "word/footnotes.xml"), `<w:ins w:id="5"`) {
			t.Errorf("%s revision:5~2 left the footnote's insertion", action)
		}
	}
}

// TestDuplicateRevisionIDsCorpus (ruling B46, DOCX_CORPUS): the two
// corpus documents whose body holds one revision id on two or more
// revisions list each under its own address (no address twice), and a
// dry-run accept at each takes exactly that entry off the list, the rest
// renumbered positionally. UnknownStyleInRedline (two pPrChange with id
// 0): revision:0~2 settles the second alone, and the next read lists the
// remaining one as revision:0.
func TestDuplicateRevisionIDsCorpus(t *testing.T) {
	for _, name := range []string{"ooxmlexport/UnknownStyleInRedline.docx", "ooxmlexport/tdf157011_ins_del_empty_cols.docx"} {
		path := laws.Private(t, corpusSample(t, name))
		_, list, ok := readRevisionLaws(t, mustRead(t, path))
		if !ok {
			t.Fatalf("%s: read refuses it", name)
		}
		if err := distinctNumbers(list); err != "" {
			t.Errorf("%s: %s", name, err)
		}
		repeated := 0
		for at, e := range list {
			if !repeatedID(list, e.number) {
				continue
			}
			repeated++
			parts, _, _, after := dryRunAccept(t, path, e.number)
			if want := renumbered(slices.Delete(slices.Clone(list), at, at+1)); !sameEntries(after, want) {
				t.Errorf("%s accept revision:%s: list after %v, want %v", name, e.number, after, want)
			}
			if !slices.Equal(parts, []string{"/word/document.xml"}) {
				t.Errorf("%s accept revision:%s: parts %v", name, e.number, parts)
			}
		}
		if repeated < 2 {
			t.Errorf("%s: %d entries share an id, want at least 2", name, repeated)
		}
	}
	path := laws.Private(t, corpusSample(t, "ooxmlexport/UnknownStyleInRedline.docx"))
	if got := listedRevisionIDs(t, path); !slices.Equal(got, []string{"0", "0~2"}) {
		t.Fatalf("UnknownStyleInRedline list %v, want [0 0~2]", got)
	}
	before := mainXML(t, path)
	r := commit(t, path, opsText(t, path, laws.Direct, atRevision("accept", "0~2")))
	if r.Outcome != Committed {
		t.Fatalf("accept revision:0~2: %s %+v", r.Outcome, r.Diagnostic)
	}
	if n, m := strings.Count(before, "<w:pPrChange "), strings.Count(mainXML(t, path), "<w:pPrChange "); n != 2 || m != 1 {
		t.Errorf("pPrChange before %d after %d, want 2 then 1", n, m)
	}
	if !strings.Contains(mainXML(t, path), `<w:pPrChange w:id="0"`) {
		t.Error("the first pPrChange went too")
	}
	_, list, _ := readRevisionLaws(t, mustRead(t, path))
	if len(list) != 1 || list[0].number != "0" {
		t.Errorf("list after accepting revision:0~2: %v, want the first one as revision:0", list)
	}
}

// TestRevisionIDOnAnUnlistedRecord: a table property change read does
// not list (it lies outside every paragraph) shares id 7 with a listed
// insertion; revision:7 names the insertion alone, so each operation
// settles or converts it and leaves the table's record, as accept and
// reject did; convert used to accept the record too. convert all still
// converts (accepts) the record.
func TestRevisionIDOnAnUnlistedRecord(t *testing.T) {
	const record = `<w:tblPrChange w:id="7" w:author="X" w:date="2020-01-01T00:00:00Z"><w:tblPr/></w:tblPrChange>`
	in := writeDocx(t, `<w:p><w:r><w:t xml:space="preserve">Text </w:t></w:r>`+insertion("7", "alpha")+`</w:p>`+
		`<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>`+record+`</w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>`+
		`<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/>`)
	for _, action := range revisionActions {
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(laws.Private(t, in), out, laws.Direct, atRevision(action, "7")); err != nil {
			t.Fatalf("%s revision:7: %v", action, err)
		}
		x := mainXML(t, out)
		if strings.Contains(x, `<w:ins w:id="7"`) {
			t.Errorf("%s revision:7 left the insertion", action)
		}
		if !strings.Contains(x, record) {
			t.Errorf("%s revision:7 changed the table's property record", action)
		}
	}
	out := filepath.Join(t.TempDir(), "out.docx")
	if err := runPlan(laws.Private(t, in), out, laws.Direct, `[{"op":"revision.convert_to_formatting","all":true}]`); err != nil {
		t.Fatal(err)
	}
	if strings.Contains(mainXML(t, out), "tblPrChange") {
		t.Error("convert all left the table's property record")
	}
}
