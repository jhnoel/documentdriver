package sheet

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/sml"
)

// commentsXML is a comments part as Excel writes one (apache-poi
// 45544.xlsx: a bold author run, then the text run), with a plain-text
// comment and a phonetic run beside.
const commentsXML = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<comments xmlns="` + sml.NSMain + `"><authors><author>Ada</author><author>Bob_x000D_</author></authors><commentList>` +
	`<comment ref="A2" authorId="0"><text><r><rPr><b/><sz val="8"/></rPr><t>Ada:</t></r><r><rPr><sz val="8"/></rPr><t xml:space="preserve">
note &amp; more</t></r><rPh sb="0" eb="1"><t>phonetic</t></rPh></text></comment>` +
	`<comment ref="C3" authorId="1"><text><t>plain</t></text><commentPr/></comment>` +
	`<comment ref="A1:B2" authorId="x"><text><t>area</t></text></comment></commentList></comments>`

// TestReadComments: authors, comments with their cells, plain text
// (runs joined, phonetic runs left out, _x escapes decoded) and spans.
func TestReadComments(t *testing.T) {
	p, err := ReadComments(commentsXML)
	if err != nil {
		t.Fatal(err)
	}
	if got := strings.Join(p.Authors, "|"); got != "Ada|Bob\r" {
		t.Errorf("authors %q", got)
	}
	if len(p.Comments) != 3 {
		t.Fatalf("%d comments", len(p.Comments))
	}
	c := p.Comments[0]
	if !c.CellOK || c.Row != 2 || c.Col != 1 || !c.AuthorOK || c.AuthorID != 0 || c.Text != "Ada:\nnote & more" {
		t.Errorf("first comment %+v", c)
	}
	if !strings.HasPrefix(commentsXML[c.Start:c.End], `<comment ref="A2"`) || !strings.HasSuffix(commentsXML[c.Start:c.End], "</comment>") {
		t.Errorf("span %q", commentsXML[c.Start:c.End])
	}
	if c := p.Comments[1]; c.Text != "plain" || c.Row != 3 || c.Col != 3 || c.AuthorID != 1 {
		t.Errorf("second comment %+v", c)
	}
	if c := p.Comments[2]; c.CellOK || c.AuthorOK {
		t.Errorf("area comment %+v", c)
	}
	if !strings.HasPrefix(commentsXML[p.AuthorsAt:], "</authors>") || !strings.HasPrefix(commentsXML[p.ListAt:], "</commentList>") {
		t.Errorf("insertion points %d %d", p.AuthorsAt, p.ListAt)
	}
	if p.Find(3, 3) != 1 || p.Find(9, 9) != -1 {
		t.Error("Find")
	}
}

// TestReadCommentsRefused: parts that cannot be edited safely.
func TestReadCommentsRefused(t *testing.T) {
	for _, x := range []string{
		`<comments xmlns="` + sml.NSMain + `"><authors/></comments>`,
		`<comments xmlns="` + sml.NSMain + `"><commentList/></comments>`,
		`<other xmlns="` + sml.NSMain + `"><authors/><commentList/></other>`,
		`<comments xmlns="` + sml.NSMain + `"><authors/><authors/><commentList/></comments>`,
		`<comments xmlns="` + sml.NSMain + `"><authors/><commentList>`,
	} {
		if _, err := ReadComments(x); err == nil {
			t.Errorf("read %s", x)
		}
	}
	p, err := ReadComments(`<x:comments xmlns:x="` + sml.NSMain + `"><x:authors/><x:commentList/></x:comments>`)
	if err != nil || p.Prefix != "x:" || !p.AuthorsEmpty || !p.ListEmpty {
		t.Errorf("prefixed empty lists: %+v %v", p, err)
	}
}

// vmlXML is a VML drawing as Excel writes one for a note beside a form
// button (closedxml CommentAndButton.xlsx, cut down).
const vmlXML = `<xml xmlns:v="urn:schemas-microsoft-com:vml"
 xmlns:o="urn:schemas-microsoft-com:office:office"
 xmlns:x="urn:schemas-microsoft-com:office:excel">
 <o:shapelayout v:ext="edit">
  <o:idmap v:ext="edit" data="1"/>
 </o:shapelayout><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202"
  path="m,l,21600r21600,l21600,xe">
  <v:stroke joinstyle="miter"/>
 </v:shapetype><v:shape id="_x0000_s1025" type="#_x0000_t202">
  <x:ClientData ObjectType="Note">
   <x:MoveWithCells/>
   <x:Anchor>
    1, 15, 0, 2, 3, 15, 4, 5</x:Anchor>
   <x:Row>0</x:Row>
   <x:Column>0</x:Column>
  </x:ClientData>
 </v:shape><v:shape id="_x0000_s1026" type="#_x0000_t201">
  <x:ClientData ObjectType="Button">
   <x:Anchor>
    0, 37, 0, 14, 1, 24, 2, 0</x:Anchor>
  </x:ClientData>
 </v:shape></xml>`

// TestReadVML: prefixes, the id block and largest id, the note type,
// and each shape with a note's cell.
func TestReadVML(t *testing.T) {
	m, err := ReadVML(vmlXML)
	if err != nil {
		t.Fatal(err)
	}
	if m.V != "v" || m.O != "o" || m.X != "x" || len(m.IDMap) != 1 || m.IDMap[0] != 1 || m.MaxShapeID != 1026 || !m.NoteType {
		t.Errorf("drawing %+v", m)
	}
	if len(m.Shapes) != 2 || !m.Shapes[0].Note || m.Shapes[0].Row != 1 || m.Shapes[0].Col != 1 || m.Shapes[1].Note {
		t.Errorf("shapes %+v", m.Shapes)
	}
	if !strings.HasPrefix(vmlXML[m.ContentEnd:], "</xml>") {
		t.Errorf("content end at %q", vmlXML[m.ContentEnd:])
	}
	if i, n := m.Note(1, 1); i != 0 || n != 1 {
		t.Errorf("Note(1,1) = %d, %d", i, n)
	}
	if i, n := m.Note(2, 2); i != -1 || n != 0 {
		t.Errorf("Note(2,2) = %d, %d", i, n)
	}
}

// TestReadVMLRefused: VML the tool will not edit: an unclosed <br> (as
// apache-poi BrNotClosed.xlsx has), a bad idmap, a note without a
// number row, a self-closing or prefixed root.
func TestReadVMLRefused(t *testing.T) {
	for _, x := range []string{
		strings.Replace(vmlXML, "<x:MoveWithCells/>", "<br>", 1),
		strings.Replace(vmlXML, `data="1"`, `data="one"`, 1),
		strings.Replace(vmlXML, "<x:Row>0</x:Row>", "<x:Row>r</x:Row>", 1),
		`<xml/>`,
		`<v:xml xmlns:v="urn:schemas-microsoft-com:vml"></v:xml>`,
	} {
		if _, err := ReadVML(x); err == nil {
			t.Errorf("read %.80s", x)
		}
	}
}

// TestReadThreaded: a thread's comments in order, with ids and
// parents (libreoffice-core threadedComment.xlsx, cut down), and
// persons.
func TestReadThreaded(t *testing.T) {
	list, err := ReadThreaded(`<ThreadedComments xmlns="http://schemas.microsoft.com/office/spreadsheetml/2018/threadedcomments"><threadedComment ref="A2" personId="{P}" id="{1}"><text>a comment</text></threadedComment><threadedComment ref="A2" personId="{P}" id="{2}" parentId="{1}"><text>A reply</text></threadedComment></ThreadedComments>`)
	if err != nil {
		t.Fatal(err)
	}
	if len(list) != 2 || list[0].Text != "a comment" || list[1].ParentID != "{1}" || list[0].Row != 2 || list[0].Col != 1 || !list[1].CellOK {
		t.Errorf("threads %+v", list)
	}
	if _, err := ReadThreaded(`<comments/>`); err == nil {
		t.Error("read a comments root as threaded")
	}
	persons, err := ReadPersons(`<personList xmlns="http://schemas.microsoft.com/office/spreadsheetml/2018/threadedcomments"><person displayName="Ada" id="{P}"/></personList>`)
	if err != nil || persons["{P}"] != "Ada" {
		t.Errorf("persons %v %v", persons, err)
	}
}

// FuzzReadComments reads arbitrary comments parts: it never panics,
// and every span it gives is inside the part and starts a comment.
func FuzzReadComments(f *testing.F) {
	f.Add(commentsXML)
	f.Add(`<x:comments xmlns:x="` + sml.NSMain + `"><x:authors/><x:commentList/></x:comments>`)
	f.Fuzz(func(t *testing.T, src string) {
		p, err := ReadComments(src)
		if err != nil {
			return
		}
		for _, c := range p.Comments {
			if c.Start < 0 || c.End > len(src) || c.Start >= c.End || src[c.Start] != '<' {
				t.Fatalf("span %d:%d of %d", c.Start, c.End, len(src))
			}
		}
		if p.AuthorsAt > len(src) || p.ListAt > len(src) {
			t.Fatal("insertion point outside the part")
		}
	})
}

// FuzzReadVML reads arbitrary VML: it never panics, and shapes are
// ordered spans inside the part, before the root's content end.
func FuzzReadVML(f *testing.F) {
	f.Add(vmlXML)
	f.Add(`<xml xmlns:x="urn:schemas-microsoft-com:office:excel"><a><x:ClientData ObjectType="Note"><x:Row>1</x:Row><x:Column>2</x:Column></x:ClientData></a></xml>`)
	f.Fuzz(func(t *testing.T, src string) {
		m, err := ReadVML(src)
		if err != nil {
			return
		}
		last := 0
		for _, s := range m.Shapes {
			if s.Start < last || s.End > m.ContentEnd || s.Start >= s.End {
				t.Fatalf("shape %d:%d after %d, content end %d", s.Start, s.End, last, m.ContentEnd)
			}
			last = s.End
		}
		if m.ContentEnd > len(src) {
			t.Fatal("content end outside the part")
		}
	})
}
