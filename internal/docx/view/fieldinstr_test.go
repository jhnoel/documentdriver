package view

import (
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
)

// delField is a paragraph holding a fully tracked-deleted complex field
// whose instruction is the w:delInstrText runs instr, with result text 7.
func delField(id string, instr ...string) string {
	var b strings.Builder
	b.WriteString(`<w:p w14:paraId="` + id + `"><w:r><w:t>See </w:t></w:r>` +
		`<w:del w:id="1" w:author="A" w:date="2020-01-01T00:00:00Z">` +
		`<w:r><w:fldChar w:fldCharType="begin"/></w:r>`)
	for _, s := range instr {
		b.WriteString(`<w:r><w:delInstrText xml:space="preserve">` + s + `</w:delInstrText></w:r>`)
	}
	b.WriteString(`<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:delText>7</w:delText></w:r>` +
		`<w:r><w:fldChar w:fldCharType="end"/></w:r></w:del></w:p>`)
	return b.String()
}

// liveField is a paragraph holding a live PAGE field.
const liveField = `<w:p w14:paraId="00000002"><w:r><w:t>Page </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r>` +
	`<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>` +
	`<w:r><w:t>3</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>`

// noInstrField is a paragraph holding a field with neither w:instrText nor
// w:delInstrText (corpus tdf154478.docx, paragraph 138EDD4D).
const noInstrField = `<w:p w14:paraId="00000003"><w:r><w:fldChar w:fldCharType="begin"/></w:r>` +
	`<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>`

// TestDeletedFieldInstruction checks B54: a tracked-deleted field shows the
// instruction its w:delInstrText runs hold (joined in document order) in
// the markup and original views, the final view has no field, a live
// field is unchanged, and a field with no instruction text has no
// data-field and one note at its paragraph.
func TestDeletedFieldInstruction(t *testing.T) {
	whole := delField("00000001", ` PAGEREF _Toc1 \h `)
	split := delField("00000001", ` PAGEREF `, `_Toc1`, ` \h `)
	for _, tc := range []struct {
		name, body string
		v          View
		want       []string
		not        []string
	}{
		{"markup", whole, Markup, []string{`See <span data-field="PAGEREF _Toc1 \h" contenteditable="false"><del data-revision="1" data-author="A">7</del></span></p>`}, []string{`data-field=""`}},
		{"markup split", split, Markup, []string{`data-field="PAGEREF _Toc1 \h"`}, []string{`data-field=""`}},
		{"original", whole, Original, []string{`<span data-field="PAGEREF _Toc1 \h"`}, []string{`data-field=""`, "<del"}},
		{"original split", split, Original, []string{`data-field="PAGEREF _Toc1 \h"`}, []string{`data-field=""`}},
		{"final", whole, Final, nil, []string{"data-field", "7"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			got := render(t, tc.body, tc.v, Options{}).HTML
			for _, w := range tc.want {
				if !strings.Contains(got, w) {
					t.Errorf("missing %s in\n%s", w, got)
				}
			}
			for _, w := range tc.not {
				if strings.Contains(got, w) {
					t.Errorf("unexpected %s in\n%s", w, got)
				}
			}
		})
	}
}

// TestDeletedFieldUnsettled checks the unsettled original view (the
// renderer that runs when the copy cannot be settled) shows a deleted
// field's w:delInstrText as its instruction too.
func TestDeletedFieldUnsettled(t *testing.T) {
	d := build(t, map[string]string{"word/document.xml": docHead + delField("00000001", ` PAGEREF `, `_Toc1 \h`) + `</w:body></w:document>`})
	for _, v := range []View{Markup, Original} {
		r := newRenderer(d, d.XML, v, Options{}, nil, false)
		out := r.renderParts(d.ParaIDs().IDs, nil)
		if r.err != nil {
			t.Fatal(r.err)
		}
		if !strings.Contains(out.HTML, `data-field="PAGEREF _Toc1 \h"`) {
			t.Errorf("view %v: no instruction in\n%s", v, out.HTML)
		}
	}
}

// TestLiveFieldUnchanged pins a live field's markup to what read gave
// before B54 (the bytes of 58b6c1a), in every view.
func TestLiveFieldUnchanged(t *testing.T) {
	want := `<span data-field="PAGE" data-ref="00000002/opaque:1" contenteditable="false">3</span>`
	for _, v := range []View{Markup, Original, Final} {
		got := render(t, liveField, v, Options{}).HTML
		if !strings.Contains(got, `<p id="00000002" data-ord="1">Page `+want+`</p>`) {
			t.Errorf("view %v:\n%s", v, got)
		}
	}
}

// TestFieldWithoutInstruction checks a field with no instruction text has
// no data-field (never an empty one) and gives one note at its paragraph.
func TestFieldWithoutInstruction(t *testing.T) {
	// A content types stream, so the package itself gives no note.
	ct := `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/></Types>`
	d := build(t, map[string]string{"[Content_Types].xml": ct, "word/document.xml": docHead + noInstrField + `</w:body></w:document>`})
	for _, v := range []View{Markup, Original, Final} {
		r, err := Render(d, v, Options{})
		if err != nil {
			t.Fatal(err)
		}
		if strings.Contains(r.HTML, "data-field") {
			t.Errorf("view %v: data-field in\n%s", v, r.HTML)
		}
		if !strings.Contains(r.HTML, `<span data-ref="00000003/opaque:1" contenteditable="false"></span>`) {
			t.Errorf("view %v: field placeholder missing in\n%s", v, r.HTML)
		}
	}
	want := []model.Note{{At: "00000003", Reason: fieldNoInstruction}}
	got := d.Pkg.Notes()
	if len(got) != 1 || got[0] != want[0] {
		t.Errorf("notes %v, want %v", got, want)
	}
}

// TestLiveFieldEditedInstruction checks a live field whose instruction
// was edited with tracking (old text in w:delInstrText inside w:del, new
// in w:instrText inside w:ins) shows what it showed before B54 in the
// markup view, the w:instrText alone, since its begin is not deleted; and
// that the unsettled final view leaves out a w:instrText inside a
// deletion while the markup view, which shows deletions, keeps it.
func TestLiveFieldEditedInstruction(t *testing.T) {
	const rev = `w:author="A" w:date="2020-01-01T00:00:00Z"`
	edited := `<w:p w14:paraId="00000004"><w:r><w:fldChar w:fldCharType="begin"/></w:r>` +
		`<w:del w:id="1" ` + rev + `><w:r><w:delInstrText xml:space="preserve"> PAGE </w:delInstrText></w:r></w:del>` +
		`<w:ins w:id="2" ` + rev + `><w:r><w:instrText xml:space="preserve"> NUMPAGES </w:instrText></w:r></w:ins>` +
		`<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>3</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>`
	if got := render(t, edited, Markup, Options{}).HTML; !strings.Contains(got, `data-field="NUMPAGES"`) {
		t.Errorf("markup:\n%s", got)
	}
	inDel := `<w:p w14:paraId="00000005"><w:r><w:fldChar w:fldCharType="begin"/></w:r>` +
		`<w:del w:id="1" ` + rev + `><w:r><w:instrText xml:space="preserve">X </w:instrText></w:r></w:del>` +
		`<w:r><w:instrText xml:space="preserve">PAGE</w:instrText></w:r>` +
		`<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>3</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>`
	d := build(t, map[string]string{"word/document.xml": docHead + inDel + `</w:body></w:document>`})
	for v, want := range map[View]string{Markup: `data-field="X PAGE"`, Final: `data-field="PAGE"`} {
		r := newRenderer(d, d.XML, v, Options{}, nil, false)
		out := r.renderParts(d.ParaIDs().IDs, nil)
		if r.err != nil {
			t.Fatal(r.err)
		}
		if !strings.Contains(out.HTML, want) {
			t.Errorf("view %v: want %s in\n%s", v, want, out.HTML)
		}
	}
}
