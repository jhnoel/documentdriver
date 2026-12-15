package apply

import (
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// fieldParaID is the stored id of the paragraph fieldDeleteRows hold.
const fieldParaID = "0A000001"

// complexField is a complex field of code instr and result runs result
// (each run's properties rpr): begin, code, separate, result, end runs.
func complexField(rpr, instr, result string) string {
	r := func(inner string) string { return `<w:r>` + rpr + inner + `</w:r>` }
	return r(`<w:fldChar w:fldCharType="begin"/>`) + r(`<w:instrText xml:space="preserve">`+instr+`</w:instrText>`) +
		r(`<w:fldChar w:fldCharType="separate"/>`) + result + r(`<w:fldChar w:fldCharType="end"/>`)
}

// textRun is a run of rpr holding text s.
func textRun(rpr, s string) string {
	return `<w:r>` + rpr + `<w:t xml:space="preserve">` + s + `</w:t></w:r>`
}

// fieldDeleteRows are paragraphs (the content of fieldParaID) whose one
// placeholder, fieldParaID/opaque:1, is a field: html of read's markup
// without it, delete listing it, must leave no trace of the field.
var fieldDeleteRows = []struct{ name, content string }{
	{"complex field", textRun("", "Before ") + complexField("", " DATE ", textRun("", "today")) + textRun("", " after.")},
	{"complex field split across formatted runs", textRun("", "Before ") +
		`<w:r><w:rPr><w:b/></w:rPr><w:fldChar w:fldCharType="begin"/></w:r>` +
		`<w:r><w:rPr><w:b/></w:rPr><w:instrText xml:space="preserve"> DATE </w:instrText></w:r>` +
		`<w:r><w:rPr><w:i/></w:rPr><w:instrText xml:space="preserve">\@ "yyyy" </w:instrText></w:r>` +
		`<w:r><w:rPr><w:b/></w:rPr><w:fldChar w:fldCharType="separate"/></w:r>` +
		textRun(`<w:rPr><w:b/></w:rPr>`, "20") + textRun(`<w:rPr><w:i/></w:rPr>`, "26") +
		`<w:r><w:rPr><w:b/></w:rPr><w:fldChar w:fldCharType="end"/></w:r>` + textRun("", " after.")},
	{"complex field in one run's code and result", textRun("", "Before ") +
		`<w:r><w:fldChar w:fldCharType="begin"/><w:instrText xml:space="preserve"> PAGE </w:instrText><w:fldChar w:fldCharType="separate"/></w:r>` +
		textRun("", "3") + `<w:r><w:fldChar w:fldCharType="end"/></w:r>` + textRun("", " after.")},
	{"complex field without a result", textRun("", "Before ") +
		`<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TC "x" </w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>` +
		textRun("", " after.")},
	{"simple field", textRun("", "Before ") + `<w:fldSimple w:instr=" PAGE ">` + textRun("", "3") + `</w:fldSimple>` + textRun("", " after.")},
	{"nested field", textRun("", "Before ") +
		complexField("", " IF 1 = 1 ", textRun("", "page ")+complexField("", " PAGE ", textRun("", "3"))) + textRun("", " after.")},
	{"field alone", complexField("", " PAGE ", textRun("", "3"))},
	// An empty w:pPr the input stored stays (rulings R4).
	{"stored empty properties", `<w:pPr></w:pPr>` + textRun("", "Before ") + complexField("", " PAGE ", textRun("", "3"))},
}

// withoutPlaceholder returns html without the span read shows for the
// placeholder at address ref (the span and all it holds), and whether
// it was there.
func withoutPlaceholder(html, ref string) (string, bool) {
	at := strings.Index(html, ` data-ref="`+ref+`"`)
	start := strings.LastIndex(html[:max(at, 0)], "<span")
	if at < 0 || start < 0 {
		return html, false
	}
	tagEnd := strings.Index(html[at:], ">")
	if tagEnd < 0 {
		return html, false
	}
	depth, i := 1, at+tagEnd+1
	for depth > 0 {
		open, end := strings.Index(html[i:], "<span"), strings.Index(html[i:], "</span>")
		if end < 0 {
			return html, false
		}
		if open >= 0 && open < end {
			depth++
			i += open + len("<span")
			continue
		}
		depth--
		i += end + len("</span>")
	}
	return html[:start] + html[i:], true
}

// fieldTrace matches what a field leaves in a story part.
var fieldTrace = regexp.MustCompile(`fldChar|instrText|fldSimple`)

// TestFieldDelete (rulings R1, R9): paragraph.replace whose html is
// read's markup without a field placeholder and whose delete lists it
// removes the whole field, its characters and code with its result:
// read after shows no placeholder at the address deleted reports, in
// both modes; tracked, the field's runs are all in the author's
// deletion (read shows them in a <del> without an address, and with an
// empty data-field: read takes a field's instruction from live code
// only); directly, no field character or code is left, and the direct
// output is the tracked output after accept. An empty w:pPr the input
// stored stays (R4).
func TestFieldDelete(t *testing.T) {
	ref := fieldParaID + "/opaque:1"
	for _, row := range fieldDeleteRows {
		in := writeDocx(t, `<w:p w14:paraId="`+fieldParaID+`" w14:textId="77777777">`+row.content+`</w:p><w:p><w:r><w:t>end</w:t></w:r></w:p>`)
		before := paragraphMarkup(t, in, []string{fieldParaID})[fieldParaID]
		html, ok := withoutPlaceholder(before, ref)
		if !ok || strings.Contains(html, "data-field") {
			t.Fatalf("%s: read does not show one field at %s:\n%s", row.name, ref, before)
		}
		spec := &ops.ReplaceParagraph{At: ops.ParagraphAddress(fieldParaID), HTML: html, Delete: []string{ref}}
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, in)
			r := commit(t, path, planOf(t, path, mode, spec))
			if !slices.Contains(r.Deleted, ref) {
				t.Errorf("%s, %s: deleted %v, want %s", row.name, mode, r.Deleted, ref)
			}
			after := paragraphMarkup(t, path, []string{fieldParaID})[fieldParaID]
			if strings.Contains(after, `data-ref="`+ref+`"`) || mode == laws.Direct && strings.Contains(after, "data-field") {
				t.Errorf("%s, %s: read still shows the field deleted reports:\n%s", row.name, mode, after)
			}
			doc := partOf(t, path, "word/document.xml")
			if mode == laws.Direct && fieldTrace.MatchString(doc) {
				t.Errorf("%s, direct: the field's characters or code stayed:\n%s", row.name, doc)
			}
			if strings.Contains(row.content, "<w:pPr></w:pPr>") && !strings.Contains(doc, "<w:pPr></w:pPr>") {
				t.Errorf("%s, %s: the stored empty w:pPr is gone:\n%s", row.name, mode, doc)
			}
			if mode == laws.Track && strings.Contains(doc, "<w:instrText") {
				t.Errorf("%s, track: field code outside the deletion:\n%s", row.name, doc)
			}
		}
		if _, _, err := directTrackAccept(t, row.name, in, spec); err != nil {
			t.Errorf("%s: refused: %v", row.name, err)
		}
	}
}

// TestFieldDeleteAcrossParagraphs: a field that begins in one paragraph
// and ends in the next is no placeholder of either; paragraph.replace
// refuses either paragraph alike in both modes, and nothing is written.
func TestFieldDeleteAcrossParagraphs(t *testing.T) {
	in := writeDocx(t, `<w:p w14:paraId="`+fieldParaID+`" w14:textId="77777777">`+textRun("", "Before ")+
		`<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>`+
		textRun("", "3")+`</w:p><w:p w14:paraId="0A000002" w14:textId="77777777">`+textRun("", "4")+
		`<w:r><w:fldChar w:fldCharType="end"/></w:r>`+textRun("", " after.")+`</w:p>`)
	markup := paragraphMarkup(t, in, []string{fieldParaID, "0A000002"})
	for _, id := range []string{fieldParaID, "0A000002"} {
		p := markup[id]
		if strings.Contains(p, "data-ref") {
			t.Fatalf("read shows a placeholder for a field across paragraphs:\n%s", p)
		}
		spec := &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: `<p>x</p>`}
		_, _, err := directTrackAccept(t, "across "+id, in, spec)
		var r refusal
		if !errors.As(err, &r) || r.d.Code != "operation_failed" {
			t.Errorf("paragraph %s of a field across paragraphs: %v, want operation_failed", id, err)
		}
	}
}

// fieldFooter is a header paragraph styled Header (a style the package
// does not declare) holding "Page " and a PAGE complex field.
const fieldFooter = `<w:p><w:pPr><w:pStyle w:val="Header"/></w:pPr>` + `<w:r><w:t xml:space="preserve">Page </w:t></w:r>` +
	`<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>` +
	`<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>`

// TestStoryFieldDelete (rulings R1, R4, R9): header.set whose html
// leaves out the story's field and its paragraph's style, with delete
// listing the field, removes the whole field in both modes (read after
// shows no placeholder), directly as track then accept; the paragraph's
// w:pPr, emptied by the style's removal, goes with it, while an empty
// w:pPr the input stored stays.
func TestStoryFieldDelete(t *testing.T) {
	for _, row := range []struct {
		name, first, html string
		emptyPPr          bool
	}{
		{"styled", fieldFooter, `<p>Page</p><p>end</p>`, false},
		{"stored empty properties", strings.Replace(fieldFooter, `<w:pPr><w:pStyle w:val="Header"/></w:pPr>`, `<w:pPr></w:pPr>`, 1), `<p>Page</p><p>end</p>`, true},
	} {
		in := storyKeepDocx(t, row.first)
		header := storyMarkups(t, in)[1]["header default"]
		if !strings.Contains(header, `data-ref="opaque:1"`) {
			t.Fatalf("%s: read shows no field placeholder:\n%s", row.name, header)
		}
		sect := ops.SectionAddress("section:1")
		spec := &ops.SetHeader{At: &sect, HTML: row.html, Delete: []string{"opaque:1"}}
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, in)
			r := commit(t, path, planOf(t, path, mode, spec))
			if !slices.Contains(r.Deleted, "opaque:1") {
				t.Errorf("%s, %s: deleted %v", row.name, mode, r.Deleted)
			}
			after := storyMarkups(t, path)[1]["header default"]
			if strings.Contains(after, `data-ref="opaque:1"`) || mode == laws.Direct && strings.Contains(after, "data-field") {
				t.Errorf("%s, %s: read still shows the field:\n%s", row.name, mode, after)
			}
			out := partOf(t, path, "word/header1.xml")
			if mode == laws.Direct {
				if fieldTrace.MatchString(out) {
					t.Errorf("%s, direct: the field's characters or code stayed:\n%s", row.name, out)
				}
				if got := strings.Contains(out, "<w:pPr></w:pPr>") || strings.Contains(out, "<w:pPr/>"); got != row.emptyPPr {
					t.Errorf("%s, direct: empty w:pPr %v, want %v:\n%s", row.name, got, row.emptyPPr, out)
				}
			}
		}
		// Tracked, "Page" is cut from the deleted space as a word of its
		// own run (B29): compared modulo plain run splits.
		if _, _, err := directTrackAcceptRuns(t, "header "+row.name, in, spec); err != nil {
			t.Errorf("header %s: refused: %v", row.name, err)
		}
	}
}

// fieldDeleteFiles is how many corpus files with a field the field
// delete sweep reads, and fieldDeletesPerFile how many fields of each
// it deletes.
const (
	fieldDeleteFiles    = 40
	fieldDeletesPerFile = 10
)

// fieldRef matches the address of a field placeholder in read's markup.
var fieldRef = regexp.MustCompile(`<span data-field="[^"]*" data-ref="([0-9A-F]{8}(?:~\d+)?/opaque:\d+)"`)

// fieldDeleteOutcome counts what deleting fields did in one file.
type fieldDeleteOutcome struct {
	// Tried: fields deleted (one plan each). Refused: plans refused (in
	// both modes alike). Law: R1 failures (deleted is not the
	// addresses the paragraph read in the input and does not in the
	// output, or the field's address still resolves), per mode, direct
	// first. Differ: plans whose paragraph reads differently directly
	// than after track then accept (R9), the field outside a hyperlink;
	// LinkDiffer: the same, the field inside one (a defect that is not
	// the field delete's: direct paragraph.replace rewrites a link whose
	// content changes, and a tab in it can take the link text's
	// formatting; it shows without a field too). Mixed: plans refused in
	// one mode only.
	Tried, Refused, Differ, LinkDiffer, Mixed int
	Law                                       [2]int
	Notes                                     []string
}

// applyResult applies specs in mode to a copy of src written to dst and
// returns the committed result, or nil when the plan is refused.
func applyResult(t *testing.T, src, dst, mode string, specs ...ops.Spec) *Result {
	t.Helper()
	if err := laws.CopyFile(src, dst); err != nil {
		t.Fatal(err)
	}
	text := planOf(t, dst, mode, specs...)
	r, err := runText(dst, text, Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome == Rejected {
		return nil
	}
	c, err := runText(dst, text, Options{Commit: r.PreviewKey, Now: "2026-01-01T00:00:00Z", View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if c.Outcome == Rejected {
		return nil
	}
	return c
}

// TestFieldDeleteCorpus deletes up to fieldDeletesPerFile field
// placeholders read shows in body paragraphs of each of the first
// fieldDeleteFiles corpus files with a field, through paragraph.replace
// of read's markup of the paragraph without the field and delete
// listing it (one plan per field), in direct and track mode, and checks
// R1 on each (deleted is exactly the content addresses the paragraph
// read in the input and does not in the output, the field's among
// them) and R9 (the paragraph reads the same directly as after track
// then accept). Needs DOCX_CORPUS.
func TestFieldDeleteCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "body fields", dir, func(b []byte) bool {
		d, err := model.OpenDocument(b)
		if err != nil {
			return false
		}
		s := string(d.XML.Doc.Root().Bytes())
		return strings.Contains(s, "<w:fldChar ") || strings.Contains(s, "<w:fldSimple ")
	})
	paths = paths[:min(len(paths), fieldDeleteFiles)]
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *fieldDeleteOutcome) {
		note := func(s string) {
			if len(o.Notes) < 12 {
				o.Notes = append(o.Notes, f.Name+" "+s)
			}
		}
		ids, els := paragraphElements(readMarkup(t, f.Path))
		for _, id := range ids {
			for _, m := range fieldRef.FindAllStringSubmatch(els[id], -1) {
				if o.Tried == fieldDeletesPerFile {
					return
				}
				ref := m[1]
				if !strings.HasPrefix(ref, id+"/") {
					continue
				}
				html, ok := withoutPlaceholder(els[id], ref)
				if !ok {
					continue
				}
				o.Tried++
				spec := &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: html, Delete: []string{ref}}
				tmp := t.TempDir()
				direct, track, settled := filepath.Join(tmp, "d.docx"), filepath.Join(tmp, "t.docx"), filepath.Join(tmp, "s.docx")
				rs := [2]*Result{applyResult(t, f.Path, direct, laws.Direct, spec), applyResult(t, f.Path, track, laws.Track, spec)}
				if rs[0] == nil || rs[1] == nil {
					if (rs[0] == nil) != (rs[1] == nil) {
						o.Mixed++
						note(id + " " + ref + ": refused in one mode only")
					}
					o.Refused++
					continue
				}
				shown := placeholderKeys(els[id])
				kept := slices.Clone(shown)
				for i, k := range kept {
					if k.ref == ref {
						kept = slices.Delete(kept, i, i+1)
						break
					}
				}
				for k, out := range []string{direct, track} {
					_, after := paragraphElements(readMarkup(t, out))
					now := placeholderKeys(after[id])
					// The content addresses are numbered by position: the
					// ones after the deleted field take the numbers before
					// them, so the law compares what each shows, in order.
					same := len(now) == len(kept)
					for i := 0; same && i < len(now); i++ {
						same = now[i].tag == kept[i].tag
					}
					if !same || !slices.Equal(rs[k].Deleted, []string{ref}) {
						o.Law[k]++
						note(id + " " + ref + " " + []string{"direct", "track"}[k] + ": deleted " + strings.Join(rs[k].Deleted, ",") + ": " + after[id])
					}
				}
				if err := settleFile(track, settled, true); err != nil {
					t.Fatalf("%s: accepting: %v", id, err)
				}
				_, d := paragraphElements(readMarkup(t, direct))
				_, s := paragraphElements(readMarkup(t, settled))
				if d[id] != s[id] {
					if inLink(els[id], ref) {
						o.LinkDiffer++
					} else {
						o.Differ++
					}
					note(id + " " + ref + " differs: " + firstDifference(s[id], d[id]))
				}
			}
		}
	})
	var sum fieldDeleteOutcome
	for _, r := range results {
		sum.Tried += r.Value.Tried
		sum.Refused += r.Value.Refused
		sum.Mixed += r.Value.Mixed
		sum.Differ += r.Value.Differ
		sum.LinkDiffer += r.Value.LinkDiffer
		sum.Law[0] += r.Value.Law[0]
		sum.Law[1] += r.Value.Law[1]
		for _, n := range r.Value.Notes {
			t.Log(n)
		}
	}
	t.Logf("%d files, %d fields deleted: %d refused (%d in one mode only); R1 failures: direct %d, track %d; read differently %d (and %d with the field in a hyperlink, not judged)",
		len(results), sum.Tried, sum.Refused, sum.Mixed, sum.Law[0], sum.Law[1], sum.Differ, sum.LinkDiffer)
	if sum.Law != [2]int{} || sum.Differ != 0 || sum.Mixed != 0 {
		t.Errorf("R1 failures %v, read differently %d, refused in one mode only %d; want none", sum.Law, sum.Differ, sum.Mixed)
	}
	if !corpustest.Sharded() && sum.Tried-sum.Refused == 0 {
		t.Error("no field was deleted")
	}
}

// placeholderKey is an equation or placeholder read shows: its address
// and its start tag up to the address (what it shows of itself).
type placeholderKey struct{ ref, tag string }

// refAttr matches a content address attribute in read's markup.
var refAttr = regexp.MustCompile(` data-ref="([0-9A-F]{8}(?:~\d+)?/(?:opaque|equation):\d+)"`)

// placeholderKeys returns the equations and placeholders html shows
// with an address, in order.
func placeholderKeys(html string) []placeholderKey {
	var out []placeholderKey
	for _, m := range refAttr.FindAllStringSubmatchIndex(html, -1) {
		lt := strings.LastIndex(html[:m[0]], "<")
		out = append(out, placeholderKey{ref: html[m[2]:m[3]], tag: html[max(lt, 0):m[0]]})
	}
	return out
}

// inLink reports whether the placeholder at address ref lies inside a
// hyperlink (an <a> element) of html, read's markup of a paragraph.
func inLink(html, ref string) bool {
	at := strings.Index(html, ` data-ref="`+ref+`"`)
	return at >= 0 && strings.Count(html[:at], "<a ") > strings.Count(html[:at], "</a>")
}
