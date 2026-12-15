package apply

import (
	"bytes"
	"errors"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/soffice"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// The comments fixture, modelled on Excel-authored files of the corpus:
// the comments part on apache-poi 45544.xlsx (a bold author run, then
// the text), the VML drawing on closedxml CommentAndButton.xlsx (a note
// beside a form button in one drawing), and the threaded comment on
// apache-poi 64759.xlsx (a threaded comment's legacy placeholder,
// authored "tc={id}", beside a plain note).
const (
	cmThreadedRel = "http://schemas.microsoft.com/office/2017/10/relationships/threadedComment"
	cmThreadedCT  = "application/vnd.ms-excel.threadedcomments+xml"
	cmThreadedNS  = "http://schemas.microsoft.com/office/spreadsheetml/2018/threadedcomments"
)

// cmComments1 is Budget's comments part: A1 (Ada, rich text) and C3
// (Bob, plain).
const cmComments1 = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<comments xmlns="` + xlsxtest.NSMain + `"><authors><author>Ada</author><author>Bob</author></authors><commentList>` +
	`<comment ref="A1" authorId="0"><text><r><rPr><b/><sz val="8"/><color indexed="81"/><rFont val="Tahoma"/><charset val="1"/></rPr><t>Ada:</t></r>` +
	`<r><rPr><sz val="8"/><color indexed="81"/><rFont val="Tahoma"/><charset val="1"/></rPr><t xml:space="preserve">
Check the total</t></r></text></comment>` +
	`<comment ref="C3" authorId="1"><text><t>Plain note</t></text></comment></commentList></comments>`

// cmNote is a note shape on (row0, col0), 0-based, with id n.
func cmNote(n, row0, col0 string) string {
	return `<v:shape id="_x0000_s` + n + `" type="#_x0000_t202" style='position:absolute;
  margin-left:59.25pt;margin-top:1.5pt;width:96pt;height:55.5pt;z-index:1;
  visibility:hidden' fillcolor="#ffffe1" o:insetmode="auto">
  <v:fill color2="#ffffe1"/>
  <v:textbox style='mso-direction-alt:auto'>
   <div style='text-align:left'></div>
  </v:textbox>
  <x:ClientData ObjectType="Note">
   <x:MoveWithCells/>
   <x:SizeWithCells/>
   <x:Anchor>
    1, 15, 0, 2, 3, 15, 4, 5</x:Anchor>
   <x:AutoFill>False</x:AutoFill>
   <x:Row>` + row0 + `</x:Row>
   <x:Column>` + col0 + `</x:Column>
  </x:ClientData>
 </v:shape>`
}

// cmVML is a VML drawing with id block block holding shapes.
func cmVML(block string, shapes ...string) string {
	return `<xml xmlns:v="urn:schemas-microsoft-com:vml"
 xmlns:o="urn:schemas-microsoft-com:office:office"
 xmlns:x="urn:schemas-microsoft-com:office:excel">
 <o:shapelayout v:ext="edit">
  <o:idmap v:ext="edit" data="` + block + `"/>
 </o:shapelayout><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202"
  path="m,l,21600r21600,l21600,xe">
  <v:stroke joinstyle="miter"/>
  <v:path gradientshapeok="t" o:connecttype="rect"/>
 </v:shapetype>` + strings.Join(shapes, "") + `</xml>`
}

// cmButton is a form button shape (closedxml CommentAndButton.xlsx).
const cmButton = `<v:shape id="_x0000_s1027" type="#_x0000_t201" style='position:absolute;
  margin-left:27.75pt;margin-top:10.5pt;width:38.25pt;height:19.5pt;z-index:2'
  fillcolor="buttonFace [67]" strokecolor="windowText [64]" o:insetmode="auto">
  <x:ClientData ObjectType="Button">
   <x:SizeWithCells/>
   <x:Anchor>
    0, 37, 0, 14, 1, 24, 2, 0</x:Anchor>
  </x:ClientData>
 </v:shape>`

// cmBook is the comments fixture: Budget with two notes and a button in
// its VML drawing, Other without comments, Thread with a threaded
// comment on B2 and a note on D4 (the note alone in its drawing).
func cmBook() xlsxtest.Book {
	return xlsxtest.Book{
		Sheets: []xlsxtest.Sheet{
			{Name: "Budget", Dimension: "A1:C3",
				Rows: `<row r="1"><c r="A1"><v>100</v></c></row><row r="3"><c r="C3"><v>3</v></c></row>`,
				End:  `<legacyDrawing r:id="rIdV1"/>`,
				Rels: []string{
					`<Relationship Id="rIdC1" Type="` + ctypes.RelComments + `" Target="../comments1.xml"/>`,
					`<Relationship Id="rIdV1" Type="` + ctypes.RelVmlDrawing + `" Target="../drawings/vmlDrawing1.vml"/>`,
				}},
			{Name: "Other", Dimension: "A1", Rows: `<row r="1"><c r="A1"><v>5</v></c></row>`},
			{Name: "Thread", Dimension: "B2:D4",
				Rows: `<row r="2"><c r="B2"><v>2</v></c></row>`,
				End:  `<legacyDrawing r:id="rIdV2"/>`,
				Rels: []string{
					`<Relationship Id="rIdT1" Type="` + cmThreadedRel + `" Target="../threadedComments/threadedComment1.xml"/>`,
					`<Relationship Id="rIdC2" Type="` + ctypes.RelComments + `" Target="../comments2.xml"/>`,
					`<Relationship Id="rIdV2" Type="` + ctypes.RelVmlDrawing + `" Target="../drawings/vmlDrawing2.vml"/>`,
				}},
		},
		Parts: []xlsxtest.Part{
			{Name: "xl/comments1.xml", ContentType: ctypes.CTSpreadsheetmlComments, Body: cmComments1},
			{Name: "xl/drawings/vmlDrawing1.vml", ContentType: ctypes.CTVmlDrawing, Body: cmVML("1", cmNote("1025", "0", "0"), cmButton, cmNote("1026", "2", "2"))},
			{Name: "xl/comments2.xml", ContentType: ctypes.CTSpreadsheetmlComments, Body: `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<comments xmlns="` + xlsxtest.NSMain + `"><authors><author>tc={T1}</author><author>Cy</author></authors><commentList>` +
				`<comment ref="B2" authorId="0" shapeId="0"><text><t>[Threaded comment]</t></text></comment>` +
				`<comment ref="D4" authorId="1" shapeId="0"><text><t>Lone note</t></text></comment></commentList></comments>`},
			{Name: "xl/drawings/vmlDrawing2.vml", ContentType: ctypes.CTVmlDrawing, Body: cmVML("2", cmNote("2049", "1", "1"), cmNote("2050", "3", "3"))},
			{Name: "xl/threadedComments/threadedComment1.xml", ContentType: cmThreadedCT, Body: `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<ThreadedComments xmlns="` + cmThreadedNS + `"><threadedComment ref="B2" dT="2026-01-01T00:00:00.00" personId="{P1}" id="{T1}"><text>Thread start</text></threadedComment>` +
				`<threadedComment ref="B2" dT="2026-01-02T00:00:00.00" personId="{P1}" id="{T2}" parentId="{T1}"><text>A reply</text></threadedComment></ThreadedComments>`},
			{Name: "xl/persons/person.xml", ContentType: ctypes.CTMsExcelPerson, Body: `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<personList xmlns="` + cmThreadedNS + `"><person displayName="Dee" id="{P1}" userId="dee" providerId="None"/></personList>`},
		},
		Rels: []string{`<Relationship Id="rIdP" Type="` + ctypes.RelPerson + `" Target="persons/person.xml"/>`},
	}
}

// commentsOf is read --kind comments of data (sheet "" for all), as
// JSON.
func commentsOf(t *testing.T, data []byte, sheet string) string {
	t.Helper()
	c, err := read.Comments(data, sheet, read.Options{})
	if err != nil {
		return "error: " + err.Error()
	}
	b, err := cli.Marshal(c.Comments)
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// TestCommentsRead: read lists the notes with their authors and plain
// text, and the thread as the thread (its author from the persons part,
// its reply), not as its legacy placeholder.
func TestCommentsRead(t *testing.T) {
	xlsxtest.Skip(t, func() {
		_, data := hlWrite(t, cmBook())
		want := `[{"at":"Budget!A1","author":"Ada","text":"Ada:\nCheck the total"},{"at":"Budget!C3","author":"Bob","text":"Plain note"},` +
			`{"at":"Thread!B2","author":"Dee","text":"Thread start","threaded":true,"replies":[{"author":"Dee","text":"A reply"}]},{"at":"Thread!D4","author":"Cy","text":"Lone note"}]`
		if got := commentsOf(t, data, ""); got != want {
			t.Errorf("comments:\n got %s\nwant %s", got, want)
		}
		if got := commentsOf(t, data, "other"); got != `[]` {
			t.Errorf("Other's comments %s", got)
		}
		if _, err := read.Comments(data, "Gone", read.Options{}); err == nil {
			t.Error("read a missing sheet's comments")
		}
	})
}

// cmCase is one comment write on cmBook: the plan, read's comments
// after, the parts that must change (and the parts that must be gone),
// and texts the VML drawings must and must not hold.
type cmCase struct {
	name     string
	plan     *ops.Plan
	comments string
	gone     []string
	vml      map[string][]string
	novml    map[string][]string
}

// cmCases are TestCommentsWrite's cases.
func cmCases() []cmCase {
	const budget = `{"at":"Budget!A1","author":"Ada","text":"Ada:\nCheck the total"},{"at":"Budget!C3","author":"Bob","text":"Plain note"}`
	const thread = `{"at":"Thread!B2","author":"Dee","text":"Thread start","threaded":true,"replies":[{"author":"Dee","text":"A reply"}]},{"at":"Thread!D4","author":"Cy","text":"Lone note"}`
	vml1 := "xl/drawings/vmlDrawing1.vml"
	return []cmCase{
		{name: "add beside notes, known author",
			plan:     ops.NewPlan(&ops.CommentAdd{At: ops.AtCell("Budget!B2"), Text: "New\nline & <tag>", Author: "Bob"}),
			comments: `[{"at":"Budget!A1","author":"Ada","text":"Ada:\nCheck the total"},{"at":"Budget!B2","author":"Bob","text":"New\nline & <tag>"},{"at":"Budget!C3","author":"Bob","text":"Plain note"},` + thread + `]`,
			vml:      map[string][]string{vml1: {`id="_x0000_s1028"`, "<x:Row>1</x:Row>\n   <x:Column>1</x:Column>", `ObjectType="Button"`, "2, 15, 0, 10, 4, 15, 4, 4"}}},
		{name: "add with a new author",
			plan:     ops.NewPlan(&ops.CommentAdd{At: ops.AtCell("Budget!D9"), Text: "Z", Author: "Zed"}),
			comments: `[` + budget + `,{"at":"Budget!D9","author":"Zed","text":"Z"},` + thread + `]`},
		{name: "add on a sheet without comments",
			plan: ops.NewPlan(&ops.CommentAdd{At: ops.AtCell("Other!A1"), Text: "First", Author: "Ada"},
				&ops.CommentAdd{At: ops.AtCell("Other!XFD1048576"), Text: "Corner", Author: "Ada"}),
			comments: `[` + budget + `,{"at":"Other!A1","author":"Ada","text":"First"},{"at":"Other!XFD1048576","author":"Ada","text":"Corner"},` + thread + `]`,
			vml: map[string][]string{"xl/drawings/vmlDrawing3.vml": {`data="3"`, `id="_x0000_s3073"`, `id="_x0000_s3074"`,
				"1, 15, 0, 2, 3, 15, 4, 5", "16380, 15, 1048571, 10, 16382, 15, 1048575, 4"}}},
		{name: "set rich text",
			plan:     ops.NewPlan(&ops.CommentSet{At: ops.AtCell("Budget!A1"), Text: "Rewritten"}),
			comments: `[{"at":"Budget!A1","author":"Ada","text":"Rewritten"},{"at":"Budget!C3","author":"Bob","text":"Plain note"},` + thread + `]`},
		{name: "delete one of two",
			plan:     ops.NewPlan(&ops.CommentDelete{At: ops.AtCell("Budget!C3")}),
			comments: `[{"at":"Budget!A1","author":"Ada","text":"Ada:\nCheck the total"},` + thread + `]`,
			vml:      map[string][]string{vml1: {`id="_x0000_s1025"`, `ObjectType="Button"`}},
			novml:    map[string][]string{vml1: {`id="_x0000_s1026"`}}},
		{name: "delete both keeps the button",
			plan:     ops.NewPlan(&ops.CommentDelete{At: ops.AtCell("Budget!C3")}, &ops.CommentDelete{At: ops.AtCell("Budget!A1")}),
			comments: `[` + thread + `]`,
			gone:     []string{"xl/comments1.xml"},
			vml:      map[string][]string{vml1: {`ObjectType="Button"`}},
			novml:    map[string][]string{vml1: {`ObjectType="Note"`}}},
		{name: "delete the note beside a thread",
			plan:     ops.NewPlan(&ops.CommentDelete{At: ops.AtCell("Thread!D4")}),
			comments: `[` + budget + `,{"at":"Thread!B2","author":"Dee","text":"Thread start","threaded":true,"replies":[{"author":"Dee","text":"A reply"}]}]`},
		{name: "add then set then delete elsewhere",
			plan: ops.NewPlan(&ops.CommentAdd{At: ops.AtCell("Thread!A1"), Text: "a", Author: "Cy"},
				&ops.CommentSet{At: ops.AtCell("Thread!A1"), Text: "b"},
				&ops.CommentDelete{At: ops.AtCell("Budget!A1")}),
			comments: `[{"at":"Budget!C3","author":"Bob","text":"Plain note"},{"at":"Thread!A1","author":"Cy","text":"b"},` + thread + `]`},
	}
}

// TestCommentsWrite: each case reads back, changes only the parts it
// lists, writes the same bytes twice, and is atomic under save faults.
func TestCommentsWrite(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range cmCases() {
			t.Run(c.name, func(t *testing.T) {
				in, before := hlWrite(t, cmBook())
				out := filepath.Join(t.TempDir(), "out.xlsx")
				res, err := Run(in, c.plan, Options{Out: out})
				if err != nil {
					t.Fatal(err)
				}
				written, err := os.ReadFile(out) //nolint:gosec // test output
				if err != nil {
					t.Fatal(err)
				}
				if got := commentsOf(t, written, ""); got != c.comments {
					t.Errorf("comments:\n got %s\nwant %s", got, c.comments)
				}
				parts, err := xlsxtest.Parts(written)
				if err != nil {
					t.Fatal(err)
				}
				for _, g := range c.gone {
					if _, ok := parts[g]; ok {
						t.Errorf("%s is still there", g)
					}
				}
				for p, wants := range c.vml {
					for _, w := range wants {
						if !strings.Contains(string(parts[p]), w) {
							t.Errorf("%s lacks %q:\n%s", p, w, parts[p])
						}
					}
				}
				for p, wants := range c.novml {
					for _, w := range wants {
						if strings.Contains(string(parts[p]), w) {
							t.Errorf("%s keeps %q", p, w)
						}
					}
				}
				checkUntouched(t, before, written, res.Parts)
				checkUnitsRoundTrip(t, written, res)
				if len(res.Hazards) != 0 {
					t.Errorf("hazards %v", res.Hazards)
				}
				again := filepath.Join(t.TempDir(), "again.xlsx")
				if _, err := Run(in, c.plan, Options{Out: again}); err != nil {
					t.Fatal(err)
				}
				if b, _ := os.ReadFile(again); !bytes.Equal(b, written) { //nolint:gosec // test output
					t.Error("a second run wrote different bytes")
				}
				checkAtomic(t, in, before, c.plan)
			})
		}
	})
}

// TestCommentsDeleteLast: deleting a sheet's only comment, alone in its
// drawing, removes the comments part, the drawing, both relationships,
// their content types and the legacyDrawing element; a later op of the
// plan can add one again.
func TestCommentsDeleteLast(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, cmBook())
		out := filepath.Join(t.TempDir(), "out.xlsx")
		p := ops.NewPlan(&ops.CommentAdd{At: ops.AtCell("Other!B2"), Text: "x", Author: "Ada"})
		if _, err := Run(in, p, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		last := filepath.Join(t.TempDir(), "last.xlsx")
		if _, err := Run(out, ops.NewPlan(&ops.CommentDelete{At: ops.AtCell("Other!B2")}), Options{Out: last}); err != nil {
			t.Fatal(err)
		}
		data, err := os.ReadFile(last) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		parts, err := xlsxtest.Parts(data)
		if err != nil {
			t.Fatal(err)
		}
		for _, g := range []string{"xl/comments3.xml", "xl/drawings/vmlDrawing3.vml"} {
			if _, ok := parts[g]; ok {
				t.Errorf("%s is still there", g)
			}
		}
		for _, s := range []string{"comments3", "vmlDrawing3"} {
			if strings.Contains(string(parts["[Content_Types].xml"]), s) || strings.Contains(string(parts["xl/worksheets/_rels/sheet2.xml.rels"]), s) {
				t.Errorf("%s is still named", s)
			}
		}
		if strings.Contains(string(parts["xl/worksheets/sheet2.xml"]), "legacyDrawing") {
			t.Error("the legacyDrawing element is still there")
		}
		// Delete and add again in one plan.
		again := filepath.Join(t.TempDir(), "again.xlsx")
		p = ops.NewPlan(&ops.CommentDelete{At: ops.AtCell("Other!B2")}, &ops.CommentAdd{At: ops.AtCell("Other!C3"), Text: "y", Author: "Ada"})
		if _, err := Run(out, p, Options{Out: again}); err != nil {
			t.Fatal(err)
		}
		data, err = os.ReadFile(again) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if got := commentsOf(t, data, "Other"); got != `[{"at":"Other!C3","author":"Ada","text":"y"}]` {
			t.Errorf("after delete and add: %s", got)
		}
	})
}

// TestCommentsIdentity: every comment read shows, sent back as
// comment.set, writes nothing, and neither does a comment added and
// deleted in one plan on a sheet that has comments.
func TestCommentsIdentity(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, before := hlWrite(t, cmBook())
		c, err := read.Comments(before, "", read.Options{})
		if err != nil {
			t.Fatal(err)
		}
		var specs []ops.Spec
		for _, e := range c.Comments {
			if !e.Threaded {
				specs = append(specs, &ops.CommentSet{At: ops.AtCell(e.At), Text: e.Text})
			}
		}
		specs = append(specs, &ops.CommentAdd{At: ops.AtCell("Budget!E5"), Text: "tmp", Author: "Ada"}, &ops.CommentDelete{At: ops.AtCell("Budget!E5")},
			&ops.CommentAdd{At: ops.AtCell("Budget!E6"), Text: "tmp", Author: "New author"}, &ops.CommentDelete{At: ops.AtCell("Budget!E6")})
		out := filepath.Join(t.TempDir(), "out.xlsx")
		res, err := Run(in, ops.NewPlan(specs...), Options{Out: out})
		if err != nil {
			t.Fatal(err)
		}
		if res.Saved != "" || len(res.Parts) != 0 {
			t.Errorf("identity write: saved %q parts %v", res.Saved, res.Parts)
		}
		if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
			t.Error("an identity write wrote a file")
		}
	})
}

// TestCommentsRefused: what the ops refuse, with the code and path.
func TestCommentsRefused(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, cmBook())
		br := cmBook()
		br.Parts[1].Body = strings.Replace(br.Parts[1].Body, "<x:MoveWithCells/>", "<br>", 1)
		brIn, _ := hlWrite(t, br)
		strict := cmBook()
		strict.Strict = true
		strictIn, _ := hlWrite(t, strict)
		long := `"` + strings.Repeat("x", 32768) + `"`
		for _, c := range []struct {
			name, in, plan, code, path string
		}{
			{"exists", in, `{"ops":[{"op":"comment.add","at":"Budget!A1","text":"x","author":"Ada"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"add on thread", in, `{"ops":[{"op":"comment.add","at":"Thread!B2","text":"x","author":"Ada"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"set thread", in, `{"ops":[{"op":"comment.set","at":"Thread!B2","text":"x"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"delete thread", in, `{"ops":[{"op":"comment.delete","at":"Thread!B2"}]}`, cli.CodeOperationFailed, "ops[0].at"},
			{"set none", in, `{"ops":[{"op":"comment.set","at":"Budget!B2","text":"x"}]}`, cli.CodeNotFound, "ops[0].at"},
			{"delete none", in, `{"ops":[{"op":"comment.delete","at":"Other!A1"}]}`, cli.CodeNotFound, "ops[0].at"},
			{"no sheet", in, `{"ops":[{"op":"comment.delete","at":"Gone!A1"}]}`, cli.CodeNotFound, "ops[0].at"},
			{"empty author", in, `{"ops":[{"op":"comment.add","at":"Budget!B2","text":"x","author":""}]}`, cli.CodeInvalidOperation, "ops[0].author"},
			{"no author", in, `{"ops":[{"op":"comment.add","at":"Budget!B2","text":"x"}]}`, cli.CodeInvalidPlan, "ops[0].author"},
			{"range", in, `{"ops":[{"op":"comment.delete","at":"Budget!A1:B2"}]}`, cli.CodeInvalidOperation, "ops[0].at"},
			{"long text", in, `{"ops":[{"op":"comment.add","at":"Budget!B2","text":` + long + `,"author":"Ada"}]}`, cli.CodeInvalidOperation, "ops[0].text"},
			{"unclosed br add", brIn, `{"ops":[{"op":"comment.add","at":"Budget!B2","text":"x","author":"Ada"}]}`, cli.CodeUnreadableTarget, "ops[0].at"},
			{"unclosed br delete", brIn, `{"ops":[{"op":"comment.delete","at":"Budget!A1"}]}`, cli.CodeUnreadableTarget, "ops[0].at"},
			{"strict new part", strictIn, `{"ops":[{"op":"comment.add","at":"Other!B2","text":"x","author":"Ada"}]}`, cli.CodeOperationFailed, "ops[0].at"},
		} {
			t.Run(c.name, func(t *testing.T) {
				p, errs := ops.ParsePlan([]byte(c.plan))
				var err error
				if len(errs) > 0 {
					err = errs
				} else {
					_, err = Run(c.in, p, Options{DryRun: true})
				}
				code, path := errCodePath(err)
				if code != c.code || path != c.path {
					t.Errorf("got %s at %s (%v), want %s at %s", code, path, err, c.code, c.path)
				}
			})
		}
		// The comment that exists is what refuses (not its note shape).
		_, err := Run(in, ops.NewPlan(&ops.CommentAdd{At: ops.AtCell("Budget!A1"), Text: "x", Author: "Ada"}), Options{DryRun: true})
		var e *cli.Error
		if !errors.As(err, &e) || e.Detail != "comment Budget!A1" {
			t.Errorf("add where a comment exists: %v (%+v)", err, e)
		}
		_, err = Run(in, ops.NewPlan(&ops.CommentSet{At: ops.AtCell("Thread!B2"), Text: "x"}), Options{DryRun: true})
		if !errors.As(err, &e) || e.Detail != "threaded comment Thread!B2" {
			t.Errorf("set on a thread: %v (%+v)", err, e)
		}
		// A note beside unreadable VML can still have its text set: the
		// drawing is not touched.
		if _, err := Run(brIn, ops.NewPlan(&ops.CommentSet{At: ops.AtCell("Budget!A1"), Text: "ok"}), Options{DryRun: true}); err != nil {
			t.Errorf("set beside unreadable VML: %v", err)
		}
	})
}

// TestCommentsLibreOffice: LibreOffice, converting a written workbook
// to xlsx again (a render check, not a validity check: no Office app is
// run), keeps the texts the plan wrote and kept and drops the one it
// deleted. Needs DD_SOFFICE or soffice.
func TestCommentsLibreOffice(t *testing.T) {
	bin := soffice.Find(os.Getenv("DD_SOFFICE"), "soffice", soffice.DefaultPaths...)
	if bin == "" {
		t.Skip("no LibreOffice (set DD_SOFFICE)")
	}
	xlsxtest.Skip(t, func() {
		in, _ := hlWrite(t, cmBook())
		dir := t.TempDir()
		out := filepath.Join(dir, "written.xlsx")
		p := ops.NewPlan(
			&ops.CommentAdd{At: ops.AtCell("Other!B2"), Text: "Brand new\nsecond line", Author: "Ada"},
			&ops.CommentAdd{At: ops.AtCell("Budget!B2"), Text: "Beside the button", Author: "Eve"},
			&ops.CommentSet{At: ops.AtCell("Budget!A1"), Text: "Rewritten text"},
			&ops.CommentDelete{At: ops.AtCell("Budget!C3")})
		if _, err := Run(in, p, Options{Out: out}); err != nil {
			t.Fatal(err)
		}
		profile := (&url.URL{Scheme: "file", Path: filepath.ToSlash(filepath.Join(dir, "profile"))}).String()
		conv := filepath.Join(dir, "conv")
		if b, err := soffice.Run(soffice.Within(t, 2*time.Minute), "", bin, "-env:UserInstallation="+profile, "--headless", "--norestore", "--nologo",
			"--nodefault", "--nolockcheck", "--convert-to", "xlsx", "--outdir", conv, out); err != nil {
			t.Fatalf("soffice: %v: %s", err, b)
		}
		data, err := os.ReadFile(filepath.Join(conv, "written.xlsx")) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		got := commentsOf(t, data, "")
		t.Logf("LibreOffice's comments: %s", got)
		for _, want := range []string{`"at":"Other!B2"`, `Brand new\nsecond line`, `"at":"Budget!B2"`, `Beside the button`, `"at":"Budget!A1"`, `Rewritten text`} {
			if !strings.Contains(got, want) {
				t.Errorf("LibreOffice lost %s", want)
			}
		}
		if strings.Contains(got, "Plain note") {
			t.Error("LibreOffice kept the deleted comment")
		}
	})
}
