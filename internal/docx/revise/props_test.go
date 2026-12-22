package revise

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestRejectPropertiesKeepsOtherMarkers: rejecting one author's change of a
// row's or cell's properties leaves another author's insertion, deletion or
// merge of it pending; rejecting everything leaves none.
func TestRejectPropertiesKeepsOtherMarkers(t *testing.T) {
	const doc = `<w:tbl><w:tr><w:trPr><w:cantSplit/><w:ins w:id="1" w:author="Bob"/><w:trPrChange w:id="2" w:author="Ann"><w:trPr><w:tblHeader/></w:trPr></w:trPrChange></w:trPr>` +
		`<w:tc><w:tcPr><w:cellMerge w:id="3" w:author="Bob"/><w:tcPrChange w:id="4" w:author="Ann"><w:tcPr/></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr></w:tbl>`
	const want = `<w:tbl><w:tr><w:trPr><w:tblHeader/><w:ins w:id="1" w:author="Bob"/></w:trPr>` +
		`<w:tc><w:tcPr><w:cellMerge w:id="3" w:author="Bob"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>`
	x := parse(t, doc)
	ann := func(n *tree.Node) bool { return model.AttrOr(n, "author") == "Ann" }
	if _, err := Settle(private(x), Scope(x), Options{Select: ann}); err != nil {
		t.Fatal(err)
	}
	if got := bodyOf(x); got != want {
		t.Errorf("Ann's changes rejected:\ngot  %s\nwant %s", got, want)
	}
	if got, all := settled(t, `<w:tbl><w:tr><w:tc><w:tcPr><w:cellMerge w:id="3"/><w:tcPrChange w:id="4"><w:tcPr/></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr></w:tbl>`, false),
		`<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>`; got != all {
		t.Errorf("everything rejected:\ngot  %s\nwant %s", got, all)
	}
}
