package revise

import (
	"strings"
	"testing"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

const head = `<w:document xmlns:w="` + model.NSW + `"><w:body>`

func settled(t *testing.T, body string, accept bool) string {
	t.Helper()
	x, err := model.ParseXML([]byte(head + body + `</w:body></w:document>`))
	if err != nil {
		t.Fatal(err)
	}
	if _, err := Settle(private(x), Scope(x), Options{Accept: accept}); err != nil {
		t.Fatal(err)
	}
	out := string(x.Doc.Bytes())
	out = strings.TrimPrefix(out, head)
	return strings.TrimSuffix(out, `</w:body></w:document>`)
}

func TestSettle(t *testing.T) {
	for _, c := range []struct {
		name, body string
		accept     bool
		want       string
	}{
		{"accept insertion", `<w:p><w:ins w:id="1"><w:r><w:t>a</w:t></w:r></w:ins></w:p>`, true, `<w:p><w:r><w:t>a</w:t></w:r></w:p>`},
		{"reject deletion revives text and field code",
			`<w:p><w:del w:id="1"><w:r><w:delText>a</w:delText><w:delInstrText>REF</w:delInstrText></w:r></w:del></w:p>`, false,
			`<w:p><w:r><w:t>a</w:t><w:instrText>REF</w:instrText></w:r></w:p>`},
		{"accept deletion keeps markers and comment references",
			`<w:p><w:del w:id="1"><w:bookmarkStart w:id="0" w:name="b"/><w:r><w:commentReference w:id="4"/><w:delText>a</w:delText></w:r></w:del></w:p>`, true,
			`<w:p><w:bookmarkStart w:id="0" w:name="b"/><w:r><w:commentReference w:id="4"/></w:r></w:p>`},
		{"accept deletion cutting a field drops its other parts",
			`<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:del w:id="1"><w:r><w:fldChar w:fldCharType="separate"/></w:r></w:del><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>`, true,
			`<w:p><w:r><w:t>1</w:t></w:r></w:p>`},
		{"deleted mark joins into the next paragraph",
			`<w:p><w:pPr><w:rPr><w:del w:id="1"/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>`, true,
			`<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>a</w:t></w:r><w:r><w:t>b</w:t></w:r></w:p>`},
		{"rejected inserted row goes with its table",
			`<w:tbl><w:tr><w:trPr><w:ins w:id="1"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`, false, `<w:p/>`},
		{"accepted deleted cell empties the table into a paragraph",
			`<w:tbl><w:tr><w:tc><w:tcPr><w:cellDel w:id="1"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`, true, `<w:p/><w:p/>`},
		{"rejected cell change restores the snapshot",
			`<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="1"/><w:tcPrChange w:id="1"><w:tcPr><w:gridSpan w:val="2"/></w:tcPr></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr></w:tbl>`, false,
			`<w:tbl><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>`},
		{"rejected paragraph change keeps the mark properties",
			`<w:p><w:pPr><w:jc w:val="left"/><w:rPr><w:b/></w:rPr><w:pPrChange w:id="1"><w:pPr><w:jc w:val="right"/></w:pPr></w:pPrChange></w:pPr></w:p>`, false,
			`<w:p><w:pPr><w:jc w:val="right"/><w:rPr><w:b/></w:rPr></w:pPr></w:p>`},
		{"rejected paragraph change made on no paragraph properties",
			`<w:p><w:pPr><w:jc w:val="left"/><w:pPrChange w:id="1"><w:pPr/></w:pPrChange></w:pPr><w:r><w:t>x</w:t></w:r></w:p><w:p><w:pPr></w:pPr></w:p><w:p><w:pPr/></w:p>`, false,
			`<w:p><w:r><w:t>x</w:t></w:r></w:p><w:p><w:pPr></w:pPr></w:p><w:p><w:pPr/></w:p>`},
		{"rejected paragraph change keeps its section properties",
			`<w:p><w:pPr><w:jc w:val="left"/><w:sectPr/><w:pPrChange w:id="1"><w:pPr/></w:pPrChange></w:pPr></w:p>`, false,
			`<w:p><w:pPr><w:sectPr/></w:pPr></w:p>`},
		// An empty record (no snapshot) recorded a paragraph or run that
		// had no properties (UnknownStyleInRedline.docx): rejecting it
		// restores none, the mark's properties kept.
		{"rejected empty paragraph change restores no properties",
			`<w:p><w:pPr><w:pStyle w:val="H1"/><w:jc w:val="left"/><w:pPrChange w:id="1"></w:pPrChange><w:rPr><w:b/></w:rPr></w:pPr></w:p>`, false,
			`<w:p><w:pPr><w:rPr><w:b/></w:rPr></w:pPr></w:p>`},
		{"rejected empty run change restores no properties",
			`<w:p><w:r><w:rPr><w:b/><w:rPrChange w:id="1"/></w:rPr><w:t>a</w:t></w:r></w:p>`, false,
			`<w:p><w:r><w:rPr></w:rPr><w:t>a</w:t></w:r></w:p>`},
		{"accepted empty paragraph change keeps the properties",
			`<w:p><w:pPr><w:pStyle w:val="H1"/><w:pPrChange w:id="1"></w:pPrChange></w:pPr></w:p>`, true,
			`<w:p><w:pPr><w:pStyle w:val="H1"/></w:pPr></w:p>`},
		{"rejected empty table grid change only drops the record",
			`<w:tbl><w:tblGrid><w:gridCol w:w="5"/><w:tblGridChange w:id="1"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>`, false,
			`<w:tbl><w:tblGrid><w:gridCol w:w="5"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>`},
		{"rejected inserted row leaves the table its rows in a content control",
			`<w:tbl><w:tr><w:trPr><w:ins w:id="1"/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:sdt><w:sdtContent><w:tr><w:tc><w:p/></w:tc></w:tr></w:sdtContent></w:sdt></w:tbl><w:p/>`, false,
			`<w:tbl><w:sdt><w:sdtContent><w:tr><w:tc><w:p/></w:tc></w:tr></w:sdtContent></w:sdt></w:tbl><w:p/>`},
		{"accepted deletion of a simple field's result takes the field",
			`<w:p><w:r><w:t>a</w:t></w:r><w:fldSimple w:instr=" DATE "><w:fldData>AA==</w:fldData><w:bookmarkStart w:id="0" w:name="b"/><w:del w:id="1"><w:r><w:delText>x</w:delText></w:r></w:del><w:bookmarkEnd w:id="0"/></w:fldSimple><w:fldSimple w:instr="PAGE"/></w:p>`, true,
			`<w:p><w:r><w:t>a</w:t></w:r><w:bookmarkStart w:id="0" w:name="b"/><w:bookmarkEnd w:id="0"/><w:fldSimple w:instr="PAGE"/></w:p>`},
		{"accepted deletions in two fields inside a simple field take all three",
			`<w:p><w:r><w:t>a</w:t></w:r><w:fldSimple w:instr="DATE"><w:fldSimple w:instr="A"><w:del w:id="1"><w:r><w:delText>x</w:delText></w:r></w:del></w:fldSimple><w:fldSimple w:instr="B"><w:bookmarkStart w:id="0" w:name="b"/><w:del w:id="2"><w:r><w:delText>y</w:delText></w:r></w:del><w:bookmarkEnd w:id="0"/></w:fldSimple></w:fldSimple></w:p>`, true,
			`<w:p><w:r><w:t>a</w:t></w:r><w:bookmarkStart w:id="0" w:name="b"/><w:bookmarkEnd w:id="0"/></w:p>`},
		{"rejected insertion of a simple field's result keeps the field",
			`<w:p><w:r><w:t>a</w:t></w:r><w:fldSimple w:instr=" DATE "><w:fldData>AA==</w:fldData><w:bookmarkStart w:id="0" w:name="b"/><w:ins w:id="1"><w:r><w:t>x</w:t></w:r></w:ins><w:bookmarkEnd w:id="0"/></w:fldSimple><w:fldSimple w:instr="PAGE"/></w:p>`, false,
			`<w:p><w:r><w:t>a</w:t></w:r><w:fldSimple w:instr=" DATE "><w:fldData>AA==</w:fldData><w:bookmarkStart w:id="0" w:name="b"/><w:bookmarkEnd w:id="0"/></w:fldSimple><w:fldSimple w:instr="PAGE"/></w:p>`},
		{"accepted deletion cutting the outer of two nested fields takes the inner one's code and characters",
			`<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>IF</w:instrText></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:instrText>x</w:instrText></w:r><w:del w:id="1"><w:r><w:fldChar w:fldCharType="separate"/></w:r></w:del><w:r><w:t>2</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>`, true,
			`<w:p><w:r><w:t>1</w:t></w:r><w:r><w:t>2</w:t></w:r></w:p>`},
		{"rejected paragraph change with the mark's properties in its snapshot keeps the paragraph's own",
			`<w:p><w:pPr><w:jc w:val="left"/><w:rPr><w:b/></w:rPr><w:pPrChange w:id="1"><w:pPr><w:jc w:val="right"/><w:rPr><w:i/></w:rPr></w:pPr></w:pPrChange></w:pPr></w:p>`, false,
			`<w:p><w:pPr><w:jc w:val="right"/><w:rPr><w:b/></w:rPr></w:pPr></w:p>`},
		{"rejected paragraph change restores the mark's properties when there are none",
			`<w:p><w:pPr><w:jc w:val="left"/><w:pPrChange w:id="1"><w:pPr><w:rPr><w:i/></w:rPr></w:pPr></w:pPrChange></w:pPr></w:p>`, false,
			`<w:p><w:pPr><w:rPr><w:i/></w:rPr></w:pPr></w:p>`},
		{"accepted change of a row's table property exceptions",
			`<w:tbl><w:tr><w:tblPrEx><w:jc w:val="left"/><w:tblPrExChange w:id="1"><w:tblPrEx><w:jc w:val="right"/></w:tblPrEx></w:tblPrExChange></w:tblPrEx><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`, true,
			`<w:tbl><w:tr><w:tblPrEx><w:jc w:val="left"/></w:tblPrEx><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"rejected change of a row's table property exceptions",
			`<w:tbl><w:tr><w:tblPrEx><w:jc w:val="left"/><w:tblPrExChange w:id="1"><w:tblPrEx><w:jc w:val="right"/></w:tblPrEx></w:tblPrExChange></w:tblPrEx><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`, false,
			`<w:tbl><w:tr><w:tblPrEx><w:jc w:val="right"/></w:tblPrEx><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"rejected change that gave a row table property exceptions",
			`<w:tbl><w:tr><w:tblPrEx><w:jc w:val="left"/><w:tblPrExChange w:id="1"><w:tblPrEx/></w:tblPrExChange></w:tblPrEx><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`, false,
			`<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"accepted numbering of a paragraph",
			`<w:p><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="1" w:author="A"/></w:numPr></w:pPr></w:p>`, true,
			`<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:p>`},
		{"rejected numbering of a paragraph",
			`<w:p><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="1" w:author="A"/></w:numPr></w:pPr></w:p>`, false,
			`<w:p></w:p>`},
		{"rejected numbering keeps the other properties",
			`<w:p><w:pPr><w:keepNext/><w:numPr><w:numId w:val="1"/><w:ins w:id="1" w:author="A"/></w:numPr></w:pPr></w:p>`, false,
			`<w:p><w:pPr><w:keepNext/></w:pPr></w:p>`},
		{"rejected change brings back numbering that is rejected too",
			`<w:p><w:pPr><w:jc w:val="left"/><w:pPrChange w:id="2"><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="1" w:author="A"/></w:numPr></w:pPr></w:pPrChange></w:pPr></w:p>`, false,
			`<w:p></w:p>`},
		{"accepted cell merge",
			`<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="1" w:vMerge="rest"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="2" w:vMerge="cont"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`, true,
			`<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:vMerge w:val="continue"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"rejected cell merge",
			`<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="1" w:vMerge="rest"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="2" w:vMerge="cont"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`, false,
			`<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"accepted cell split",
			`<w:tbl><w:tr><w:tc><w:tcPr><w:cellMerge w:id="1" w:vMergeOrig="rest"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:cellMerge w:id="2" w:vMergeOrig="cont"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`, true,
			`<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"rejected cell split",
			`<w:tbl><w:tr><w:tc><w:tcPr><w:cellMerge w:id="1" w:vMergeOrig="rest"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:cellMerge w:id="2" w:vMergeOrig="cont"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`, false,
			`<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:vMerge w:val="continue"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"accepted cell merge with a property change",
			`<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/><w:cellMerge w:id="1" w:vMerge="rest"/><w:tcPrChange w:id="3"><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="4" w:vMerge="cont"/></w:tcPr></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`, true,
			`<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"rejected cell merge with a property change",
			`<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/><w:cellMerge w:id="1" w:vMerge="rest"/><w:tcPrChange w:id="3"><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="4" w:vMerge="cont"/></w:tcPr></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`, false,
			`<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"cell merge giving no state",
			`<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/><w:cellMerge w:id="1"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`, true,
			`<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"accepted row both inserted and deleted",
			`<w:tbl><w:tr><w:trPr><w:ins w:id="1"/><w:del w:id="2"/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`, true,
			`<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
		{"rejected row both inserted and deleted",
			`<w:tbl><w:tr><w:trPr><w:ins w:id="1"/><w:del w:id="2"/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`, false,
			`<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>`},
	} {
		if got := settled(t, c.body, c.accept); got != c.want {
			t.Errorf("%s:\ngot  %s\nwant %s", c.name, got, c.want)
		}
	}
}

// private is a region over a private copy of the parsed part x.
func private(x *model.XML) *edit.Handle { return edit.Private(docxedit.Format, x.Root()) }

// TestSettleEmptiedLinks: with DropEmptiedLinks, a hyperlink that
// settling a wrapper inside it leaves without content goes, its range
// markers staying in its place; a hyperlink that keeps content, or that
// was empty before, stays; without the option every hyperlink stays.
func TestSettleEmptiedLinks(t *testing.T) {
	const keptEmpty = `<w:hyperlink w:anchor="a"/>`
	for _, c := range []struct {
		name, body string
		accept     bool
		want       string
	}{
		{"accepted deletion empties the link",
			`<w:p><w:hyperlink w:anchor="a"><w:del w:id="1"><w:bookmarkStart w:id="0" w:name="b"/><w:r><w:delText>x</w:delText></w:r></w:del></w:hyperlink>` + keptEmpty + `</w:p>`, true,
			`<w:p><w:bookmarkStart w:id="0" w:name="b"/>` + keptEmpty + `</w:p>`},
		{"rejected insertion empties the link",
			`<w:p><w:r><w:t>a</w:t></w:r><w:hyperlink w:anchor="a"><w:ins w:id="1"><w:r><w:t>x</w:t></w:r></w:ins></w:hyperlink></w:p>`, false,
			`<w:p><w:r><w:t>a</w:t></w:r></w:p>`},
		{"a link with content left stays",
			`<w:p><w:hyperlink w:anchor="a"><w:del w:id="1"><w:r><w:delText>x</w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t>y</w:t></w:r></w:ins></w:hyperlink></w:p>`, true,
			`<w:p><w:hyperlink w:anchor="a"><w:r><w:t>y</w:t></w:r></w:hyperlink></w:p>`},
	} {
		x, err := model.ParseXML([]byte(head + c.body + `</w:body></w:document>`))
		if err != nil {
			t.Fatal(err)
		}
		if _, err := Settle(private(x), Scope(x), Options{Accept: c.accept, DropEmptiedLinks: true}); err != nil {
			t.Fatal(err)
		}
		got := strings.TrimSuffix(strings.TrimPrefix(string(x.Doc.Bytes()), head), `</w:body></w:document>`)
		if got != c.want {
			t.Errorf("%s:\ngot  %s\nwant %s", c.name, got, c.want)
		}
		if plain := settled(t, c.body, c.accept); !strings.Contains(plain, "<w:hyperlink") {
			t.Errorf("%s: without the option the link went: %s", c.name, plain)
		}
	}
}

// TestSettleEmptiedMarkProperties: with DropEmptiedLinks, the w:rPr of
// a paragraph mark that settling its revision leaves empty goes, and
// its w:pPr when that is left empty too; mark properties that keep
// something, and empty ones the input already had, stay; without the
// option (the Reviser's direct mode, which drops the containers it made
// itself) the emptied w:rPr stays.
func TestSettleEmptiedMarkProperties(t *testing.T) {
	const kept = `<w:p><w:pPr><w:rPr></w:rPr></w:pPr></w:p><w:p><w:pPr/></w:p><w:p><w:pPr><w:rPr/></w:pPr></w:p>`
	for _, c := range []struct {
		name, body string
		accept     bool
		want       string
	}{
		{"accepted inserted mark",
			`<w:p><w:pPr><w:rPr><w:ins w:id="1"/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>` + kept, true,
			`<w:p><w:r><w:t>x</w:t></w:r></w:p>` + kept},
		{"accepted inserted mark of a styled paragraph",
			`<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:rPr><w:ins w:id="1"/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`, true,
			`<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`},
		{"accepted inserted mark with run properties",
			`<w:p><w:pPr><w:rPr><w:ins w:id="1"/><w:b/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`, true,
			`<w:p><w:pPr><w:rPr><w:b/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`},
		{"rejected deleted mark",
			`<w:p><w:pPr><w:rPr><w:del w:id="1"/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p><w:p/>` + kept, false,
			`<w:p><w:r><w:t>x</w:t></w:r></w:p><w:p/>` + kept},
		{"rejected deleted mark of a styled paragraph",
			`<w:p><w:pPr><w:pStyle w:val="Quote"/><w:rPr><w:del w:id="1"/></w:rPr></w:pPr></w:p><w:p/>`, false,
			`<w:p><w:pPr><w:pStyle w:val="Quote"/></w:pPr></w:p><w:p/>`},
		{"rejected mark property change made on no mark properties",
			`<w:p><w:pPr><w:rPr><w:b/><w:rPrChange w:id="1"><w:rPr/></w:rPrChange></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>` + kept, false,
			`<w:p><w:r><w:t>x</w:t></w:r></w:p>` + kept},
		{"rejected mark property change of a styled paragraph",
			`<w:p><w:pPr><w:jc w:val="center"/><w:rPr><w:i/><w:rPrChange w:id="1"><w:rPr></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p>`, false,
			`<w:p><w:pPr><w:jc w:val="center"/></w:pPr></w:p>`},
		{"rejected mark property change restoring properties",
			`<w:p><w:pPr><w:rPr><w:i/><w:rPrChange w:id="1"><w:rPr><w:b/></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p>`, false,
			`<w:p><w:pPr><w:rPr><w:b/></w:rPr></w:pPr></w:p>`},
		{"accepted mark property change that removed every property",
			`<w:p><w:pPr><w:rPr><w:rPrChange w:id="1"><w:rPr><w:b/></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p>` + kept, true,
			`<w:p></w:p>` + kept},
	} {
		x, err := model.ParseXML([]byte(head + c.body + `</w:body></w:document>`))
		if err != nil {
			t.Fatal(err)
		}
		if _, err := Settle(private(x), Scope(x), Options{Accept: c.accept, DropEmptiedLinks: true}); err != nil {
			t.Fatal(err)
		}
		got := strings.TrimSuffix(strings.TrimPrefix(string(x.Doc.Bytes()), head), `</w:body></w:document>`)
		if got != c.want {
			t.Errorf("%s:\ngot  %s\nwant %s", c.name, got, c.want)
		}
		if plain := settled(t, c.body, c.accept); strings.Count(plain, "<w:rPr></w:rPr>") <= strings.Count(c.want, "<w:rPr></w:rPr>") && !strings.Contains(c.body, "<w:b/>") {
			t.Errorf("%s: without the option the emptied mark properties went: %s", c.name, plain)
		}
	}
}

// TestSettleSnapshotMarkProperties: settling only a w:rPrChange inside
// a w:pPrChange's snapshot (a selection by id) leaves the snapshot's
// w:rPr and w:pPr in place, emptied or not: they are not a paragraph's
// mark properties, and the w:pPrChange needs its w:pPr.
func TestSettleSnapshotMarkProperties(t *testing.T) {
	const body = `<w:p><w:pPr><w:jc w:val="center"/><w:pPrChange w:id="1"><w:pPr><w:rPr><w:i/><w:rPrChange w:id="2"><w:rPr/></w:rPrChange></w:rPr></w:pPr></w:pPrChange></w:pPr></w:p>`
	const want = `<w:p><w:pPr><w:jc w:val="center"/><w:pPrChange w:id="1"><w:pPr><w:rPr></w:rPr></w:pPr></w:pPrChange></w:pPr></w:p>`
	x, err := model.ParseXML([]byte(head + body + `</w:body></w:document>`))
	if err != nil {
		t.Fatal(err)
	}
	pick := func(n *tree.Node) bool { return model.IsW(n, "rPrChange") }
	if _, err := Settle(private(x), Scope(x), Options{Select: pick, DropEmptiedLinks: true}); err != nil {
		t.Fatal(err)
	}
	if got := strings.TrimSuffix(strings.TrimPrefix(string(x.Doc.Bytes()), head), `</w:body></w:document>`); got != want {
		t.Errorf("got  %s\nwant %s", got, want)
	}
}

// TestSettleAsksOnce: settling one author's rows, cells or wrappers among
// many of another's asks about each revision a few times, not again for
// each one settled: the cost is linear in their number.
func TestSettleAsksOnce(t *testing.T) {
	const pairs = 200
	for _, c := range []struct{ name, before, unit, after string }{
		{"rows", `<w:tbl>`, `<w:tr><w:trPr><w:ins w:id="1" w:author="A"/></w:trPr><w:tc><w:p/></w:tc></w:tr>`, `</w:tbl><w:p/>`},
		{"cells", `<w:tbl>`, `<w:tr><w:tc><w:tcPr><w:cellIns w:id="1" w:author="A"/></w:tcPr><w:p/></w:tc></w:tr>`, `</w:tbl><w:p/>`},
		{"wrappers", `<w:p>`, `<w:ins w:id="1" w:author="A"><w:r><w:t>a</w:t></w:r></w:ins>`, `</w:p>`},
	} {
		x := parse(t, c.before+strings.Repeat(c.unit+strings.Replace(c.unit, `"A"`, `"B"`, 1), pairs)+c.after)
		asked := 0
		sel := func(n *tree.Node) bool { asked++; return model.AttrOr(n, "author") == "B" }
		done, err := Settle(private(x), Scope(x), Options{Accept: true, Select: sel})
		if err != nil {
			t.Fatal(err)
		}
		if done != pairs || asked > 20*pairs {
			t.Errorf("%s: %d settled, asked %d times for %d revisions", c.name, done, asked, 2*pairs)
		}
	}
}
