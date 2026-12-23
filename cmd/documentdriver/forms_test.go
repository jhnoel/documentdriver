package main

import (
	"bytes"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestOtherForms checks that a value written in another form that can mean
// one thing only writes the file that the standard form writes.
func TestOtherForms(t *testing.T) {
	files := fixtures(t)
	files["pptx"] = "../../testdata/soffice/diagram.pptx"
	dir := t.TempDir()
	apply := func(format, op string) []byte {
		t.Helper()
		ops := `{"ops":[{` + op + `}]}`
		if format == "xlsx" {
			ops = `{"ops":[{"op":"range.set","at":"Sheet1!A1:B2","values":[[1,2],[3,4]]},{` + op + `}]}`
		}
		plan, out := write(t, "plan.json", ops), filepath.Join(dir, "out."+format)
		if code, _, stderr := exec(format, "apply", files[format], plan, "-o", out, "--seed", "1"); code != cli.ExitOK {
			t.Fatalf("%s: %s", op, stderr)
		}
		b, err := os.ReadFile(out)
		if err != nil {
			t.Fatal(err)
		}
		return b
	}
	for _, c := range []struct{ format, op, other, standard string }{
		{"xlsx", `"op":"row.insert","at":"VALUE","position":"before","count":2`, `Sheet1!2`, `Sheet1!2:2`},
		{"xlsx", `"op":"row.format","at":"VALUE","height":30`, `Sheet1!2`, `Sheet1!2:2`},
		{"xlsx", `"op":"row.delete","at":"VALUE"`, `Sheet1!1`, `Sheet1!1:1`},
		{"xlsx", `"op":"column.insert","at":"VALUE","position":"after","count":1`, `Sheet1!A`, `Sheet1!A:A`},
		{"xlsx", `"op":"column.format","at":"VALUE","width":20`, `Sheet1!b`, `Sheet1!B:B`},
		{"xlsx", `"op":"column.delete","at":"VALUE"`, `Sheet1!A`, `Sheet1!A:A`},
		{"xlsx", `"op":"sheet.rename","at":"VALUE","name":"Data"`, `Sheet1`, `sheet:Sheet1`},
		{"xlsx", `"op":"sheet.duplicate","at":"VALUE","name":"Copy"`, `Sheet1`, `sheet:Sheet1`},
		{"xlsx", `"op":"range.format","at":"Sheet1!A1","fill":"VALUE"`, `#ffCC00`, `ffCC00`},
		{"xlsx", `"op":"range.format","at":"Sheet1!A1","color":"VALUE"`, `#FF0000`, `FF0000`},
		{"xlsx", `"op":"range.format","at":"Sheet1!A1","border":"thin","border_color":"VALUE"`, `#FF0000`, `FF0000`},
		{"xlsx", `"op":"range.set_conditional_format","at":"Sheet1!A1:A2","rules":[{"type":"expression","formulas":["=A1>1"],"dxf":{"fill":"VALUE"}}]`, `#FFCC00`, `FFCC00`},
		{"xlsx", `"op":"range.set_validation","at":"Sheet1!A1:A2","type":"list","items":["1","3"],"show_error_message":true,"error":VALUE`, `"Pick one"`, `{"text":"Pick one"}`},
		{"xlsx", `"op":"range.set_validation","at":"Sheet1!A1:A2","type":"none","show_input_message":true,"prompt":VALUE`, `"Pick one"`, `{"text":"Pick one"}`},
		{"pptx", `"op":"object.set","at":"slide1/s4","line":{"color":VALUE}`, `"#4472c4"`, `{"hex":"#4472c4"}`},
		{"pptx", `"op":"object.set","at":"slide1/s6","to_glue":"VALUE"`, `slide1/s4:2`, `s4:2`},
		{"pptx", `"op":"object.add","at":"slide1","kind":"connector","name":"c","geom":"line","from":[1,1],"to":[50,50],"from_glue":"VALUE","to_glue":"none"`, `slide1/s4:2`, `s4:2`},
	} {
		other := apply(c.format, strings.Replace(c.op, "VALUE", c.other, 1))
		if standard := apply(c.format, strings.Replace(c.op, "VALUE", c.standard, 1)); !bytes.Equal(other, standard) {
			t.Errorf("%s: %s writes another file than %s", c.op, c.other, c.standard)
		}
	}
}

// TestFormsWithTwoMeanings checks that a value that could mean more is
// refused, with the form to write.
func TestFormsWithTwoMeanings(t *testing.T) {
	files := fixtures(t)
	files["pptx"] = "../../testdata/soffice/diagram.pptx"
	for _, c := range []struct{ format, op, hint string }{
		{"xlsx", `"op":"row.delete","at":"Sheet1!A4"`, `write Sheet1!4:4`},
		{"xlsx", `"op":"row.insert","at":"Sheet1!A4:C6","position":"before","count":1`, `write Sheet1!4:6`},
		{"xlsx", `"op":"column.format","at":"Sheet1!B1","width":9`, `write Sheet1!B:B`},
		{"pptx", `"op":"object.set","at":"slide1/s4","fill":"#FF0000"`, `write {"hex":"#FF0000"}`},
		{"pptx", `"op":"object.set","at":"slide1/s4","line":"#FF0000"`, `write {"color":{"hex":"#FF0000"}}`},
		{"pptx", `"op":"object.set","at":"slide1/s4","fill":"red"`, ``},
	} {
		plan := write(t, "plan.json", `{"ops":[{`+c.op+`}]}`)
		_, _, stderr := exec(c.format, "apply", files[c.format], plan, "--dry-run")
		if _, e := errorObject(t, stderr); e.Hint != c.hint {
			t.Errorf("%s: %s", c.op, stderr)
		}
	}
}
