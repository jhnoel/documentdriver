package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
)

// messagesSlide is the slide the operation refusal messages are checked
// on: shapes s2 ("Title") and s3 ("Body"), a table frame s4, a connector
// s5, a shape s7 with no text body, and a group s10 holding shapes s11
// and s12.
func messagesSlide() []byte {
	cxn := `<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="5" name="Connector 5"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>` +
		`<p:spPr><a:xfrm><a:off x="457200" y="2286000"/><a:ext cx="914400" cy="0"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom></p:spPr></p:cxnSp>`
	bare := `<p:sp><p:nvSpPr><p:cNvPr id="7" name="Bare 7"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>` +
		`<p:spPr><a:xfrm><a:off x="457200" y="3200400"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:sp>`
	grp := `<p:grpSp><p:nvGrpSpPr><p:cNvPr id="10" name="Group 10"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>` +
		`<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="4572000" cy="914400"/><a:chOff x="0" y="0"/><a:chExt cx="4572000" cy="914400"/></a:xfrm></p:grpSpPr>` +
		pptxtest.Shape(11, "One") + pptxtest.Shape(12, "Two") + `</p:grpSp>`
	tbl := pptxtest.TblPr + pptxtest.Grid(1) + pptxtest.Row(pptxtest.Cell("", "c"))
	return pptxtest.Slide(pptxtest.Shape(2, "Title"), pptxtest.Shape(3, "Body"), pptxtest.TableFrame(4, tbl), cxn, bare, grp)
}

// internalForms are the spellings of the write layer that never reach a
// message or detail an agent sees: the workspace's object key
// (slide1#2), the packages' error prefixes and mc:AlternateContent
// branch numbers (hunt5 #5).
var internalForms = []string{"#", "edit:", "prop:", "ops:", "text:", "opc:", "branch"}

// TestOperationMessages: an operation's refusal names what is wrong in
// the plan's terms, at the most specific path: object addresses as a
// plan writes them (slide1/s2), no write-layer prefix or branch number,
// and the field at fault (hunt5 #5).
func TestOperationMessages(t *testing.T) {
	path := pptxtest.Deck(t, messagesSlide())
	for _, c := range []struct {
		op              string
		code, path, msg string
	}{
		{`{"op":"text.replace","at":"slide1/s2","select":"zzz","with":"X"}`, cli.CodeNotFound, "ops[0].select", `"zzz"`},
		{`{"op":"text.replace","at":"slide1/s2","select":"Title","with":"X","occurrence":5}`, cli.CodeNotFound, "ops[0].occurrence", "1 time"},
		{`{"op":"text.replace","at":"slide1/s7","select":"a","with":"X"}`, cli.CodeOperationFailed, "ops[0].at", "slide1/s7: the object has no text body"},
		{`{"op":"group.create","at":["slide1/s2","slide1/s11"],"name":"G"}`, cli.CodeOperationFailed, "ops[0].at[1]", "slide1/s11 is not in the same container as slide1/s2"},
		{`{"op":"group.create","at":["slide1/s2","slide1/s2"],"name":"G"}`, cli.CodeInvalidOperation, "ops[0].at[1]", "slide1/s2 is named twice"},
		{`{"op":"object.reorder","at":"slide1/s2","to":"slide1/s11","position":"before"}`, cli.CodeOperationFailed, "ops[0].to", "slide1/s11"},
		{`{"op":"object.reorder","at":"slide1/s2","to":"slide1/s2","position":"before"}`, cli.CodeOperationFailed, "ops[0].to", "itself"},
		{`{"op":"object.set","at":"slide1/s2","from_glue":"s3:0"}`, cli.CodeOperationFailed, "ops[0].from_glue", "only connectors"},
		{`{"op":"object.set","at":"slide1/s5","text":{"anchor":"t"}}`, cli.CodeOperationFailed, "ops[0].text", "no text"},
		{`{"op":"object.set","at":"slide1/s5","html":"<p>x</p>"}`, cli.CodeOperationFailed, "ops[0].html", "connector"},
		{`{"op":"text.set","at":"slide1/s5","html":"<p>x</p>"}`, cli.CodeOperationFailed, "ops[0].at", "connector"},
		{`{"op":"object.set","at":"slide1/s2","first":"h"}`, cli.CodeOperationFailed, "ops[0].first", "connector"},
		{`{"op":"object.set","at":"slide1/s2","crop":[10,0,0,0]}`, cli.CodeOperationFailed, "ops[0].crop", "pictures"},
		{`{"op":"object.move","at":"slide1/s4","dx":1}`, cli.CodeOperationFailed, "ops[0].at", "slide1/s4"},
		{`{"op":"object.add","at":"slide1/s4","kind":"shape","name":"x","geom":"rect","box":[0,0,10,10]}`, cli.CodeOperationFailed, "ops[0].at", "slide1/s4"},
		{`{"op":"group.fit","at":"slide1/s2"}`, cli.CodeOperationFailed, "ops[0].at", "slide1/s2 is not a group"},
		{`{"op":"object.duplicate","at":"slide1/s4"}`, cli.CodeOperationFailed, "ops[0].at", "slide1/s4 is a graphic frame"},
		{`{"op":"text.set","at":"slide1/s10","html":"<p>x</p>"}`, cli.CodeOperationFailed, "ops[0].at", "slide1/s10 is a group, which holds no text"},
		{`{"op":"object.set","at":"slide1/s5","crop":[10,0,0,0]}`, cli.CodeOperationFailed, "ops[0].crop", "not a connector"},
		{`{"op":"object.set","at":"slide1/s2","name":"n","line":{"w":1},"from_glue":"s3:0"}`, cli.CodeOperationFailed, "ops[0].from_glue", "slide1/s2"},
		{`{"op":"group.ungroup","at":"slide1/s2"}`, cli.CodeOperationFailed, "ops[0].at", "slide1/s2 is not a group"},
		{`{"op":"object.add","at":"slide1/s2","kind":"shape","name":"x","geom":"rect","box":[0,0,10,10]}`, cli.CodeOperationFailed, "ops[0].at", "slide1/s2 is not a group"},
	} {
		_, err := Run(path, []byte(`{"ops":[`+c.op+`]}`), Options{DryRun: true})
		var ce *cli.Error
		if !lawRefusal(err, &ce) {
			t.Errorf("%s: %v, want %s", c.op, err, c.code)
			continue
		}
		text := ce.Message + " " + ce.Detail + " " + ce.Hint
		bad := ""
		for _, f := range internalForms {
			if strings.Contains(text, f) {
				bad = f
			}
		}
		if ce.Code != c.code || ce.Path != c.path || !strings.Contains(text, c.msg) || bad != "" {
			t.Errorf("%s:\n got %s at %s %q\nwant %s at %s with %q (internal form %q)", c.op, ce.Code, ce.Path, text, c.code, c.path, c.msg, bad)
		}
	}
}
