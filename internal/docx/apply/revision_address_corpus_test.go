package apply

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// T37 laws L1 to L3 (ruling B39): every revision number read shows
// resolves to the revision it is shown on. internal/laws.Suite models a
// property set and read back, which a revision address is not; these
// laws use its private copies and corpustest's per-file runs, and the
// atomicity and identity rows of the revision address are in
// TestRevisionAddressSequence.

// shownNumber matches a revision number in read's markup: a tracked
// change's data-revision and a paragraph mark's data-break-ins or
// data-break-del. Every revision the markup shows has one (ruling B46:
// a repeated id is shown as "N~k"), so an empty one is a defect.
var shownNumber = regexp.MustCompile(`data-(?:revision|break-ins|break-del)="([^"]*)"`)

// noteAsideRE matches one notes aside of read's markup and its kind.
var noteAsideRE = regexp.MustCompile(`(?s)<aside data-notes="(footnote|endnote)">.*?</aside>`)

// listedRevision is one entry of read --kind revisions: its number, its
// part ("" for the main document) and, for a note entry, the address
// read shows it under.
type listedRevision struct {
	number, part, paragraph string
}

// revisionLaws is what TestRevisionNumbersCorpus found on one document.
type revisionLaws struct {
	// Read is 1 when read accepted the document.
	Read int
	// Numbers counts the revision numbers its markup shows, NoteNumbers
	// those of its notes' asides, and Settled the note numbers whose
	// dry-run accept held L2 and L3; Repeated counts the body, header and
	// footer entries whose id another entry holds, and RepeatedSettled
	// those whose dry-run accept held L3.
	Numbers, NoteNumbers, Settled, Repeated, RepeatedSettled int
}

// readRevisionLaws returns read's markup and its revisions list of b,
// ok false when read refuses the document.
func readRevisionLaws(t *testing.T, b []byte) (markup string, list []listedRevision, ok bool) {
	t.Helper()
	opt := read.Options{Equation: math.OMMLToLaTeX}
	doc, err := read.Read(b, "document", "", opt)
	if err != nil {
		return "", nil, false
	}
	markup, _ = doc.Object()["markup"].(string)
	revs, err := read.Read(b, "revisions", "", opt)
	if err != nil {
		t.Fatalf("read accepts the document, read --kind revisions refuses it: %v", err)
	}
	for _, e := range revs.Value["revisions"].([]any) {
		o := e.(read.Object)
		id, _ := o["id"].(string)
		part, _ := o["part"].(string)
		para, _ := o["paragraph"].(string)
		number, isRevision := strings.CutPrefix(id, "revision:")
		if !isRevision {
			t.Fatalf("list entry id %q is not a revision address", id)
		}
		list = append(list, listedRevision{number, part, para})
	}
	return markup, list, true
}

// notesPartOf is the notes part of an aside kind.
func notesPartOf(kind string) string {
	return "word/" + kind + "s.xml"
}

// dryRunAccept previews revision.accept at revision:number on the
// document at path (nothing is written) and returns the parts it would
// change, less the main document when its only change is the stored
// paragraph id repairs every save writes (withoutIDRepairs), the ids of
// changed, deleted, and the revisions list of its output.
func dryRunAccept(t *testing.T, path, number string) (parts, changed, deleted []string, after []listedRevision) {
	t.Helper()
	in := mustRead(t, path)
	var before read.Object
	res, err := runText(path, opsText(t, path, "direct", atRevision("accept", number)),
		Options{View: viewOpt, Input: func(d *model.Document) { before = read.Units(d) }})
	if err != nil {
		t.Fatal(err)
	}
	if res.Outcome != Previewed {
		t.Fatalf("accept revision:%s: %s %+v", number, res.Outcome, res.Diagnostic)
	}
	if res.Snapshot == nil {
		t.Fatalf("accept revision:%s changes nothing", number)
	}
	out := filepath.Join(t.TempDir(), "dry.docx")
	if err := os.WriteFile(out, res.Snapshot, 0o600); err != nil {
		t.Fatal(err)
	}
	parts = withoutIDRepairs(t, in, out, res.Parts)
	full, deleted := ChangedUnits(before, res, false)
	for _, e := range full {
		id, _ := e.(read.Object)["id"].(string)
		changed = append(changed, id)
	}
	_, after, ok := readRevisionLaws(t, res.Snapshot)
	if !ok {
		t.Fatalf("accept revision:%s: read refuses the output", number)
	}
	return parts, changed, deleted, after
}

// checkNoteNumbers holds laws L2 and L3 on the document at path, whose
// markup and list read gave: each number a note's aside shows is a list
// entry of that aside's notes part (L1 for the asides), and a dry-run
// accept at it commits, changes exactly that part and takes exactly that
// entry off the list (the element the list came from is the one the
// address resolved to). A tracked change's number (data-revision) lists
// the entry's paragraph as changed and nothing else, and deletes
// nothing; a paragraph mark's (data-break-*) lists it as changed or
// deleted: accepting a deleted mark joins the paragraph to the next one,
// whose address the joined paragraph keeps, and the note's reference
// paragraph is changed as well (ruling B38: a note paragraph gone has
// the reference's address as its nearest).
func checkNoteNumbers(t *testing.T, path, markup string, list []listedRevision, o *revisionLaws) {
	t.Helper()
	for _, aside := range noteAsideRE.FindAllStringSubmatch(markup, -1) {
		part := notesPartOf(aside[1])
		for _, m := range shownNumber.FindAllStringSubmatch(aside[0], -1) {
			number := m[1]
			if number == "" {
				continue
			}
			o.NoteNumbers++
			at := slices.IndexFunc(list, func(e listedRevision) bool { return e.number == number })
			if at < 0 || list[at].part != part {
				t.Errorf("%s aside number %s: first list entry %v, want one in %s", aside[1], number, list[max(at, 0):min(at+1, len(list))], part)
				continue
			}
			entry := list[at]
			parts, changed, deleted, after := dryRunAccept(t, path, number)
			ok := true
			if !slices.Equal(parts, []string{"/" + part}) {
				t.Errorf("L2 accept revision:%s: parts %v, want [/%s]", number, parts, part)
				ok = false
			}
			mark := !strings.HasPrefix(m[0], "data-revision=")
			switch {
			case !mark && (!slices.Equal(changed, []string{entry.paragraph}) || len(deleted) > 0):
				t.Errorf("L2 accept revision:%s: changed %v deleted %v, want changed [%s] (the entry's paragraph)", number, changed, deleted, entry.paragraph)
				ok = false
			case mark && !slices.Contains(changed, entry.paragraph) && !slices.Contains(deleted, entry.paragraph):
				t.Errorf("L2 accept revision:%s (a paragraph mark): changed %v deleted %v, want %s in one of them", number, changed, deleted, entry.paragraph)
				ok = false
			}
			want := renumbered(slices.Delete(slices.Clone(list), at, at+1))
			if !sameEntries(after, want) {
				t.Errorf("L3 accept revision:%s: list after %v, want %v", number, after, want)
				ok = false
			}
			if ok {
				o.Settled++
			}
		}
	}
}

// checkRepeatedNumbers holds law L3 for every entry of the body, a
// header or a footer whose id another entry holds (ruling B46): a
// dry-run accept at its address (N or N~k) commits and takes exactly
// that entry off the list, the rest renumbered positionally (renumbered),
// so each address names the element its entry came from. Note entries
// are checkNoteNumbers'.
func checkRepeatedNumbers(t *testing.T, path string, list []listedRevision, o *revisionLaws) {
	t.Helper()
	for at, e := range list {
		if !repeatedID(list, e.number) || strings.HasPrefix(e.part, "word/footnotes") || strings.HasPrefix(e.part, "word/endnotes") {
			continue
		}
		o.Repeated++
		_, _, _, after := dryRunAccept(t, path, e.number)
		if want := renumbered(slices.Delete(slices.Clone(list), at, at+1)); !sameEntries(after, want) {
			t.Errorf("L3 accept revision:%s: list after %v, want %v", e.number, after, want)
			continue
		}
		o.RepeatedSettled++
	}
}

// storedID is the stored w:id of a listed number: the number without
// its "~k".
func storedID(number string) string {
	id, _, _ := strings.Cut(number, "~")
	return id
}

// repeatedID reports whether another entry of list has number's stored
// id.
func repeatedID(list []listedRevision, number string) bool {
	n := 0
	for _, e := range list {
		if storedID(e.number) == storedID(number) {
			n++
		}
	}
	return n > 1
}

// renumbered returns list numbered as read numbers it (ruling B46): the
// first entry with a stored id under the id, the kth under "id~k".
func renumbered(list []listedRevision) []listedRevision {
	seen := map[string]int{}
	out := make([]listedRevision, len(list))
	for i, e := range list {
		id := storedID(e.number)
		seen[id]++
		e.number = id
		if k := seen[id]; k > 1 {
			e.number = id + "~" + strconv.Itoa(k)
		}
		out[i] = e
	}
	return out
}

// distinctNumbers returns what is wrong with list's numbers (L1, ruling
// B46): an address listed twice, or a list not numbered positionally;
// "" when nothing is.
func distinctNumbers(list []listedRevision) string {
	seen := map[string]bool{}
	for _, e := range list {
		if seen[e.number] {
			return "revision:" + e.number + " is listed twice"
		}
		seen[e.number] = true
	}
	if want := renumbered(list); !sameEntries(list, want) {
		return fmt.Sprintf("list %v is not numbered in list order (want %v)", list, want)
	}
	return ""
}

// sameEntries reports whether two lists hold the same numbers in the
// same parts in the same order (positions and locations may move).
func sameEntries(a, b []listedRevision) bool {
	return slices.EqualFunc(a, b, func(x, y listedRevision) bool { return x.number == y.number && x.part == y.part })
}

// TestRevisionNumbersCorpus (T37 laws L1, L2 and L3 with ruling B46,
// DOCX_CORPUS): on every corpus document read accepts, every revision
// its markup shows has a number (data-revision, data-break-ins,
// data-break-del), each the number of an entry of read --kind
// revisions, and the list holds no address twice and is numbered in
// list order (N, then N~2, ...) (L1). Every number a note's aside shows
// names, as revision:N, the revision of that note: a dry-run
// revision.accept commits, its parts are that notes part, its changed is
// the entry's paragraph (L2), and the list after lacks exactly that
// entry, the rest renumbered positionally (L3); likewise every body,
// header and footer entry whose id repeats (L3).
func TestRevisionNumbersCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	t.Parallel()
	paths := scanCorpus(t, "revision-numbers", dir, func([]byte) bool { return true })
	var sum revisionLaws
	for _, r := range corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *revisionLaws) {
		markup, list, ok := readRevisionLaws(t, mustRead(t, f.Path))
		if !ok {
			return
		}
		o.Read = 1
		listed := map[string]bool{}
		for _, e := range list {
			listed[e.number] = true
		}
		if err := distinctNumbers(list); err != "" {
			t.Errorf("L1: %s", err)
		}
		var missing []string
		for _, m := range shownNumber.FindAllStringSubmatch(markup, -1) {
			o.Numbers++
			if !listed[m[1]] && !slices.Contains(missing, m[0]) {
				missing = append(missing, m[0])
			}
		}
		if len(missing) > 0 {
			t.Errorf("L1: markup shows revision numbers read --kind revisions does not list: %v", missing)
		}
		private := laws.Private(t, f.Path)
		checkNoteNumbers(t, private, markup, list, o)
		checkRepeatedNumbers(t, private, list, o)
	}) {
		sum.Read += r.Value.Read
		sum.Numbers += r.Value.Numbers
		sum.Repeated += r.Value.Repeated
		sum.RepeatedSettled += r.Value.RepeatedSettled
		sum.NoteNumbers += r.Value.NoteNumbers
		sum.Settled += r.Value.Settled
	}
	t.Logf("documents read %d; numbers shown %d; note numbers %d, settled by address %d; repeated-id entries %d, settled by address %d",
		sum.Read, sum.Numbers, sum.NoteNumbers, sum.Settled, sum.Repeated, sum.RepeatedSettled)
	if !corpustest.Sharded() && sum.NoteNumbers == 0 {
		t.Error("no corpus document shows a note revision number: L2 checked nothing")
	}
}

// TestNoteRevisionAfterBodyEdit (T37 rows A1 and X1 together,
// DOCX_CORPUS): after a tracked body edit on tdf121784, whose new
// revisions take ids above every story's (Rule A), footnote 2's
// revision:3 and revision:2 still settle the footnote's insertions, and
// the body edit's own numbers settle the body.
func TestNoteRevisionAfterBodyEdit(t *testing.T) {
	path := laws.Private(t, corpusSample(t, tdf121784))
	trackAs(t, path, "T37", `[{"op":"text.replace","at":"692ABC33","select":"Text","with":"Txt"}]`)
	if got := sortedNumbers(listedRevisionIDs(t, path)); !slices.Equal(got, []string{"0", "1", "2", "3", "4", "5", "6", "7"}) {
		t.Fatalf("list after the body edit %v, want 0 to 7", got)
	}
	tabFootnote := `<span data-tab="true">` + "\t" + `</span>footnote`
	for _, step := range []struct {
		id      string
		subs    [][2]string
		part    string
		changed []string
		list    []string
	}{
		{"3", [][2]string{{`<ins data-revision="3" data-author="User2 ">` + tabFootnote + `</ins>`, tabFootnote}},
			footnotes, []string{"692ABC33"}, []string{"0", "1", "2", "4", "5", "6", "7"}},
		{"2", [][2]string{{`<ins data-revision="2" data-author="User2 "><opaque data-ref="opaque:3" data-kind="note-mark"></opaque></ins>`,
			`<opaque data-ref="opaque:3" data-kind="note-mark"></opaque>`}},
			footnotes, []string{"692ABC33"}, []string{"0", "1", "4", "5", "6", "7"}},
		{"7", [][2]string{{`<ins data-revision="7" data-author="T37">Txt</ins>`, `Txt`}},
			"/word/document.xml", []string{"692ABC33"}, []string{"0", "1", "4", "5", "6"}},
	} {
		inBytes := mustRead(t, path)
		want := substitute(t, readMarkup(t, path), step.subs)
		if got := changedIDsOf(t, path, "direct", atRevision("accept", step.id)); !slices.Equal(got, step.changed) {
			t.Errorf("accept revision:%s: changed %v, want %v", step.id, got, step.changed)
		}
		r := commit(t, path, opsText(t, path, "direct", atRevision("accept", step.id)))
		if r.Outcome != Committed {
			t.Fatalf("accept revision:%s: %s %+v", step.id, r.Outcome, r.Diagnostic)
		}
		if step.part != "/word/document.xml" {
			if got := withoutIDRepairs(t, inBytes, path, r.Parts); !slices.Equal(got, []string{step.part}) {
				t.Errorf("accept revision:%s: parts %v, want [%s]", step.id, r.Parts, step.part)
			}
		} else if !slices.Equal(r.Parts, []string{step.part}) {
			t.Errorf("accept revision:%s: parts %v, want [%s]", step.id, r.Parts, step.part)
		}
		if got := readMarkup(t, path); got != want {
			t.Errorf("accept revision:%s: markup\n got %s\nwant %s", step.id, got, want)
		}
		if got := sortedNumbers(listedRevisionIDs(t, path)); !slices.Equal(got, step.list) {
			t.Errorf("accept revision:%s: list after %v, want %v", step.id, got, step.list)
		}
	}
}
