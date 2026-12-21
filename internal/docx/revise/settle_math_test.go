package revise

import (
	"strings"
	"testing"
)

// TestSettleMath settles revisions recorded inside an equation, the form
// CT_OMath and CT_CtrlPr give them: w:ins and w:del around the math runs,
// and in a structure's m:ctrlPr for the structure itself. The expected
// values follow the schema's meaning of those marks; no Word-authored
// sample of a tracked equation is in the corpora.
func TestSettleMath(t *testing.T) {
	const ns = ` xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"`
	run := func(text string) string { return `<m:r><m:t>` + text + `</m:t></m:r>` }
	rev := func(kind, id, content string) string {
		return `<w:` + kind + ` w:id="` + id + `">` + content + `</w:` + kind + `>`
	}
	// whole is E=mc^2 with every run and the superscript under kind.
	whole := func(kind string) string {
		return `<m:oMath` + ns + `>` + rev(kind, "1", run("E=m")) +
			`<m:sSup><m:sSupPr><m:ctrlPr>` + rev(kind, "2", `<w:rPr><w:i/></w:rPr>`) + `</m:ctrlPr></m:sSupPr>` +
			`<m:e>` + rev(kind, "3", run("c")) + `</m:e><m:sup>` + rev(kind, "4", run("2")) + `</m:sup></m:sSup></m:oMath>`
	}
	const plain = `<m:oMath` + ns + `><m:r><m:t>E=m</m:t></m:r>` +
		`<m:sSup><m:sSupPr><m:ctrlPr><w:rPr><w:i/></w:rPr></m:ctrlPr></m:sSupPr>` +
		`<m:e><m:r><m:t>c</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath>`
	text := `<w:r><w:t>a</w:t></w:r>`
	for _, c := range []struct {
		name, body string
		accept     bool
		want       string
	}{
		{"accepted deletion of a whole equation leaves no equation",
			`<w:p>` + text + whole("del") + `</w:p>`, true, `<w:p>` + text + `</w:p>`},
		{"rejected insertion of a whole equation leaves no equation",
			`<w:p>` + text + whole("ins") + `</w:p>`, false, `<w:p>` + text + `</w:p>`},
		{"rejected deletion of a whole equation restores it",
			`<w:p>` + text + whole("del") + `</w:p>`, false, `<w:p>` + text + plain + `</w:p>`},
		{"accepted insertion of a whole equation keeps it",
			`<w:p>` + text + whole("ins") + `</w:p>`, true, `<w:p>` + text + plain + `</w:p>`},
		{"accepted deletion of a display equation takes its m:oMathPara",
			`<w:p><m:oMathPara` + ns + `><m:oMath>` + rev("del", "1", run("x")) + `</m:oMath></m:oMathPara></w:p>`, true, `<w:p></w:p>`},
		{"a display equation keeps its other line",
			`<w:p><m:oMathPara` + ns + `><m:oMath>` + rev("del", "1", run("x")) + `</m:oMath><m:oMath>` + run("y") + `</m:oMath></m:oMathPara></w:p>`, true,
			`<w:p><m:oMathPara` + ns + `><m:oMath>` + run("y") + `</m:oMath></m:oMathPara></w:p>`},
		{"a deleted structure leaves its live content in its place",
			`<w:p><m:oMath` + ns + `>` + run("a") + `<m:f><m:fPr><m:type m:val="bar"/><m:ctrlPr>` + rev("del", "1", "") + `</m:ctrlPr></m:fPr>` +
				`<m:num><m:argPr/>` + run("b") + `</m:num><m:den>` + run("c") + `<m:ctrlPr/></m:den></m:f>` + run("d") + `</m:oMath></w:p>`, true,
			`<w:p><m:oMath` + ns + `>` + run("a") + run("b") + run("c") + run("d") + `</m:oMath></w:p>`},
		{"a deleted matrix leaves the content of its rows",
			`<w:p><m:oMath` + ns + `><m:m><m:mPr><m:ctrlPr>` + rev("del", "1", "") + `</m:ctrlPr></m:mPr>` +
				`<m:mr><m:e>` + run("a") + `</m:e><m:e>` + run("b") + `</m:e></m:mr><m:mr><m:e>` + run("c") + `</m:e></m:mr></m:m></m:oMath></w:p>`, true,
			`<w:p><m:oMath` + ns + `>` + run("a") + run("b") + run("c") + `</m:oMath></w:p>`},
		{"a deleted exponent leaves its empty argument and the equation",
			`<w:p><m:oMath` + ns + `><m:sSup><m:e>` + run("c") + `</m:e><m:sup>` + rev("del", "1", run("2")) + `</m:sup></m:sSup></m:oMath></w:p>`, true,
			`<w:p><m:oMath` + ns + `><m:sSup><m:e>` + run("c") + `</m:e><m:sup></m:sup></m:sSup></m:oMath></w:p>`},
		{"an empty equation the document had stays",
			`<w:p><m:oMath` + ns + `></m:oMath><m:oMath` + ns + `>` + run("a") + rev("del", "1", run("x")) + `</m:oMath></w:p>`, true,
			`<w:p><m:oMath` + ns + `></m:oMath><m:oMath` + ns + `>` + run("a") + `</m:oMath></w:p>`},
		{"a mark in an argument's own m:ctrlPr goes alone",
			`<w:p><m:oMath` + ns + `><m:sSup><m:e>` + run("c") + `<m:ctrlPr>` + rev("del", "1", "") + `</m:ctrlPr></m:e><m:sup>` + run("2") + `</m:sup></m:sSup></m:oMath></w:p>`, true,
			`<w:p><m:oMath` + ns + `><m:sSup><m:e>` + run("c") + `<m:ctrlPr></m:ctrlPr></m:e><m:sup>` + run("2") + `</m:sup></m:sSup></m:oMath></w:p>`},
	} {
		if got := settled(t, c.body, c.accept); got != c.want {
			t.Errorf("%s:\n got %s\nwant %s", c.name, strings.TrimSpace(got), c.want)
		}
	}
}
