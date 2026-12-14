package ops

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// TestNoteAnchor: Excel's placement (corpus apache-poi 45544.xlsx,
// closedxml CommentAndButton.xlsx: "1, 15, 0, 2, 3, 15, 4, 5" on A1),
// moved left or up at the grid's edges.
func TestNoteAnchor(t *testing.T) {
	for _, c := range []struct {
		row, col int
		want     string
	}{
		{1, 1, "1, 15, 0, 2, 3, 15, 4, 5"},
		{2, 2, "2, 15, 0, 10, 4, 15, 4, 4"},
		{10, 3, "3, 15, 8, 10, 5, 15, 12, 4"},
		{1048576, 16384, "16380, 15, 1048571, 10, 16382, 15, 1048575, 4"},
		{1048574, 16382, "16378, 15, 1048569, 10, 16380, 15, 1048573, 4"},
	} {
		if got := NoteAnchor(c.row, c.col); got != c.want {
			t.Errorf("NoteAnchor(%d, %d) = %q, want %q", c.row, c.col, got, c.want)
		}
	}
}

// kernelComments is a comments part with comments on B2 and D4.
const kernelComments = `<comments xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><authors><author>Ada</author><author>Bob</author></authors><commentList>` +
	`<comment ref="B2" authorId="0"><text><t>b</t></text></comment><comment ref="D4" authorId="1"><text><r><t>d</t></r></text><commentPr/></comment></commentList></comments>`

// TestCommentsKernel: add keeps row-major order and appends a new
// author; set replaces only the text child; delete drops the last
// author only when no other comment names it.
func TestCommentsKernel(t *testing.T) {
	part, err := sheet.ReadComments(kernelComments)
	if err != nil {
		t.Fatal(err)
	}
	refs := func(x string) string {
		p, err := sheet.ReadComments(x)
		if err != nil {
			t.Fatal(err)
		}
		var out []string
		for _, c := range p.Comments {
			out = append(out, c.Ref+":"+p.Authors[c.AuthorID]+":"+c.Text)
		}
		return strings.Join(out, " ")
	}
	for _, c := range []struct {
		row, col int
		author   string
		want     string
	}{
		{1, 5, "", "E1:Ada:n B2:Ada:b D4:Bob:d"},
		{2, 3, "", "B2:Ada:b C2:Ada:n D4:Bob:d"},
		{4, 3, "", "B2:Ada:b C4:Ada:n D4:Bob:d"},
		{9, 1, "Cy", "B2:Ada:b D4:Bob:d A9:Cy:n"},
	} {
		id := 0
		auth := ""
		if c.author != "" {
			id = 2
			auth, _ = AuthorElement("", c.author)
		}
		el, err := CommentElement("", CommentRef(c.row, c.col), id, "n")
		if err != nil {
			t.Fatal(err)
		}
		out, err := CommentsAdd(kernelComments, part, c.row, c.col, el, auth)
		if err != nil {
			t.Fatal(err)
		}
		if got := refs(out); got != c.want {
			t.Errorf("add at (%d, %d): %s, want %s", c.row, c.col, got, c.want)
		}
	}
	out, err := CommentsSetText(kernelComments, part, 1, "new <&>")
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(out, `<comment ref="D4" authorId="1"><text><t xml:space="preserve">new &lt;&amp;&gt;</t></text><commentPr/></comment>`) {
		t.Errorf("set: %s", out)
	}
	if !AuthorUnused(part, 1) || AuthorUnused(part, 0) {
		t.Error("AuthorUnused: Bob (last, D4 only) is unused, Ada (not last) is not")
	}
	out, err = CommentsDelete(kernelComments, part, 1, true)
	if err != nil {
		t.Fatal(err)
	}
	if got := refs(out); got != "B2:Ada:b" || strings.Contains(out, "Bob") {
		t.Errorf("delete D4: %s (%s)", got, out)
	}
}

// kernelVML is a drawing with id block 2 and a note on B2 (_x0000_s2049).
const kernelVML = `<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:x="urn:schemas-microsoft-com:office:excel">` +
	`<o:shapelayout v:ext="edit"><o:idmap v:ext="edit" data="2"/></o:shapelayout>` +
	`<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"/>` +
	`<v:shape id="_x0000_s2049" type="#_x0000_t202"><x:ClientData ObjectType="Note"><x:Row>1</x:Row><x:Column>1</x:Column></x:ClientData></v:shape></xml>`

// TestVMLKernel: a note gets the next id in the drawing's block, the
// first id of fresh in a drawing without blocks, and is refused past
// its blocks; deleting the last note of the note type drops the type,
// so add then delete gives the drawing back.
func TestVMLKernel(t *testing.T) {
	read := func(x string) sheet.VML {
		m, err := sheet.ReadVML(x)
		if err != nil {
			t.Fatal(err)
		}
		return m
	}
	m := read(kernelVML)
	out, err := VMLAddNote(kernelVML, m, 3, 3, 9999)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(out, `id="_x0000_s2050"`) || strings.Count(out, "<v:shapetype") != 1 {
		t.Errorf("add in block 2: %s", out)
	}
	back, n, err := VMLDeleteNotes(out, read(out), 3, 3)
	if err != nil || n != 1 || back != kernelVML {
		t.Errorf("delete the added note: %d %v\n%s", n, err, back)
	}
	none, n, err := VMLDeleteNotes(kernelVML, m, 5, 5)
	if err != nil || n != 0 || none != kernelVML {
		t.Errorf("delete where no note is: %d %v", n, err)
	}
	b2, n, err := VMLDeleteNotes(kernelVML, m, 2, 2)
	if err != nil || n != 1 || strings.Contains(b2, "_x0000_t202") || strings.Contains(b2, "v:shape ") {
		t.Errorf("delete the only note: %d %v\n%s", n, err, b2)
	}
	full := strings.Replace(kernelVML, `id="_x0000_s2049"`, `id="_x0000_s3071"`, 1)
	if _, err := VMLAddNote(full, read(full), 3, 3, 0); err == nil {
		t.Error("an id past the drawing's blocks was accepted")
	}
	bare := `<xml><v:shape xmlns:v="urn:schemas-microsoft-com:vml" id="_x0000_s7"/></xml>`
	out, err = VMLAddNote(bare, read(bare), 1, 1, 3073)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(out, `<v:shape xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:x="urn:schemas-microsoft-com:office:excel" id="_x0000_s3073"`) {
		t.Errorf("add to a drawing without blocks or root declarations: %s", out)
	}
	if _, err := sheet.ReadVML(out); err != nil {
		t.Errorf("the result does not read: %v", err)
	}
	blocks, err := VMLIDBlocks(`<xml><o:idmap data="1, 3,7"/><br></xml>`)
	if err != nil || len(blocks) != 3 || blocks[2] != 7 {
		t.Errorf("VMLIDBlocks: %v %v", blocks, err)
	}
	if _, err := VMLIDBlocks(`<xml><o:idmap data="x"/></xml>`); err == nil {
		t.Error("VMLIDBlocks took data x")
	}
}
