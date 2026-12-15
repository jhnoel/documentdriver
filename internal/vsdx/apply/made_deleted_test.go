package apply

import (
	"bytes"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// madeDeletedRow is one create-then-delete (or set-then-restore)
// pair: a plan whose operations net to nothing, on a fixture or a
// corpus drawing (corpus, relative to VSDX_CORPUS's repos), the
// fixture's members patched by patch (vsdxtest.Patched) when set. open,
// when set, says why the pair is not yet a byte no-op (a finding left
// for the owner); such a row checks the weaker property that holds,
// that read shows the page as the input had it.
type madeDeletedRow struct {
	name, fixture, corpus, plan string
	page, open                  string
	patch                       map[string][2]string
}

// madeDeletedRows are the pairs of the vsdx-made-deleted sweep, one
// row per pair and drawing shape that exercised a distinct path.
var madeDeletedRows = []madeDeletedRow{
	{name: "object.add/delete", fixture: "v1-minimal", plan: `{"ops":[
 {"op":"object.add","at":"page0","as":"a","geom":"rect","box":[10,10,50,50]},
 {"op":"object.delete","at":"$a"}]}`},
	{name: "object.duplicate/delete", fixture: "v1-minimal", plan: `{"ops":[
 {"op":"object.duplicate","at":"page0/s1","as":"d","dx":10,"dy":10},
 {"op":"object.delete","at":"$d"}]}`},
	{name: "group.create/ungroup", fixture: "v5-glue", plan: `{"ops":[
 {"op":"group.create","at":["page0/s1","page0/s2"],"as":"g"},
 {"op":"group.ungroup","at":"$g"}]}`},
	{name: "group.create/ungroup rotated", fixture: "v9-rotation", page: "page0",
		open: "ungroup writes Angle 1.5707963267948966 where the input stored 1.570796326794897 (same value, other digits)",
		plan: `{"ops":[
 {"op":"group.create","at":["page0/s1","page0/s2"],"as":"g"},
 {"op":"group.ungroup","at":"$g"}]}`},
	{name: "page.add/delete with objects", fixture: "v1-minimal", plan: `{"ops":[
 {"op":"page.add","name":"Made","as":"p"},
 {"op":"object.add","at":"$p","as":"a","geom":"rect","box":[10,10,50,50]},
 {"op":"object.add","at":"$p","geom":"ellipse","box":[100,10,50,50]},
 {"op":"object.add","at":"$p","kind":"connector","from":[60,60],"to":[300,300]},
 {"op":"page.delete","at":"$p"}]}`},
	{name: "layer add/delete via page.set, no layers", fixture: "v1-minimal", plan: `{"ops":[
 {"op":"page.set","at":"page0","layers":[{"name":"Made"}]},
 {"op":"page.set","at":"page0","layers":[]}]}`},
	{name: "layer add/delete via page.set, layers", fixture: "v8-pages", plan: `{"ops":[
 {"op":"page.set","at":"page0","layers":[{"name":"Flowchart","index":0},{"name":"Connector","index":1},{"name":"Made"}]},
 {"op":"page.set","at":"page0","layers":[{"name":"Flowchart","index":0},{"name":"Connector","index":1}]}]}`},
	{name: "prop.add/delete, no Property section", fixture: "v1-minimal", plan: `{"ops":[
 {"op":"prop.add","at":"page0/s1","name":"Made","type":"string","value":"x"},
 {"op":"prop.delete","at":"page0/s1/prop:Made"}]}`},
	{name: "prop.add/delete, empty Property section kept", fixture: "v1-minimal",
		patch: map[string][2]string{"visio/pages/page1.xml": {"</Section><Text>", "</Section><Section N='Property'/><Text>"}},
		plan: `{"ops":[
 {"op":"prop.add","at":"page0/s1","name":"Made","type":"string","value":"x"},
 {"op":"prop.delete","at":"page0/s1/prop:Made"}]}`},
	{name: "prop.add/delete, Property section", fixture: "v6-data", plan: `{"ops":[
 {"op":"prop.add","at":"page0/s1","name":"Made","type":"string","value":"x"},
 {"op":"prop.delete","at":"page0/s1/prop:Made"}]}`},
	{name: "hyperlinks set/cleared", fixture: "v1-minimal", plan: `{"ops":[
 {"op":"object.set","at":"page0/s1","hyperlinks":[{"address":"https://example.com/"}]},
 {"op":"object.set","at":"page0/s1","hyperlinks":[]}]}`},
	{name: "text set/restored", fixture: "v1-minimal", page: "page0",
		open: "text.set writes the canonical text XML (explicit Character and Paragraph rows, a pp mark); restoring read's html keeps it",
		plan: `{"ops":[
 {"op":"text.set","at":"page0/s1","html":"<p>made</p>"},
 {"op":"text.set","at":"page0/s1","html":"<p><b>Hello</b></p>"}]}`},
	{name: "connector add/delete, point glue", fixture: "v5-glue", plan: `{"ops":[
 {"op":"object.add","at":"page0","as":"c","kind":"connector","from_glue":"s1:1","to_glue":"s2:1"},
 {"op":"object.delete","at":"$c"}]}`},
	{name: "connector add/delete, first Connects of the page", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.add","at":"page0","as":"c","kind":"connector","from_glue":"s1:1","to_glue":"s2:1"},
 {"op":"object.delete","at":"$c"}]}`},
	{name: "connector glued and unglued, first Connects of the page", fixture: "v2-master", plan: `{"ops":[
 {"op":"object.add","at":"page0","as":"c","kind":"connector","from":[400,600],"to":[500,700]},
 {"op":"object.set","at":"$c","from_glue":"s1:1"},
 {"op":"object.set","at":"$c","from_glue":"none"},
 {"op":"object.delete","at":"$c"}]}`},
	{name: "connector add/delete, Dynamic connector master", corpus: "libvisio/src/test/data/color-boxes.vsdx", plan: `{"ops":[
 {"op":"object.add","at":"page0","as":"c","master":"master4","from_glue":"s68","to_glue":"s69"},
 {"op":"object.delete","at":"$c"}]}`},
	{name: "arrowheads set/restored", fixture: "v5-glue", plan: `{"ops":[
 {"op":"object.set","at":"page0/s3","line":{"begin":"triangle","end":"stealth"}},
 {"op":"object.set","at":"page0/s3","line":{"begin":"none","end":"none"}}]}`},
	{name: "arrowheads set/restored, stored arrow kept", fixture: "v5-glue",
		patch: map[string][2]string{"visio/pages/page1.xml": {"<Cell N='EndX' V='4.5'/><Cell N='EndY' V='9'/><Cell N='ObjType' V='2'/>", "<Cell N='EndX' V='4.5'/><Cell N='EndY' V='9'/><Cell N='ObjType' V='2'/><Cell N='EndArrow' V='0'/>"}},
		plan: `{"ops":[
 {"op":"object.set","at":"page0/s3","line":{"end":"stealth"}},
 {"op":"object.set","at":"page0/s3","line":{"end":"none"}}]}`},
}

// TestMadeThenDeletedIsNoOp applies each pair of madeDeletedRows and
// checks the contract's no-op (checkMadeDeleted).
func TestMadeThenDeletedIsNoOp(t *testing.T) {
	for _, row := range madeDeletedRows {
		t.Run(row.name, func(t *testing.T) { checkMadeDeleted(t, row) })
	}
}

// checkMadeDeleted applies the plan of row and checks the contract's
// no-op (§4): parts, changed and deleted are empty, new_base equals
// base, nothing is saved and no file is written. An open row checks
// instead that read shows its page as the input had it, and logs why
// it is not a no-op.
func checkMadeDeleted(t *testing.T, row madeDeletedRow) {
	t.Helper()
	src := madeDeletedSource(t, row)
	input, err := os.ReadFile(src)
	if err != nil {
		t.Fatal(err)
	}
	p, errs := ops.ParsePlan([]byte(row.plan))
	if len(errs) != 0 {
		t.Fatal(errs)
	}
	out := filepath.Join(t.TempDir(), "out.vsdx")
	res, err := Run(src, p, Options{Out: out})
	if err != nil {
		t.Fatal(err)
	}
	if row.open != "" {
		t.Logf("open: %s", row.open)
		madeDeletedSameRead(t, input, out, row.page)
		return
	}
	if len(res.Parts) != 0 || len(res.Changed) != 0 || len(res.Deleted) != 0 {
		t.Errorf("parts %v changed %s deleted %v, want all empty", res.Parts, res.Changed, res.Deleted)
	}
	if res.NewBase != res.Base || res.Saved != "" {
		t.Errorf("new_base %s saved %q, want base %s and nothing saved", res.NewBase, res.Saved, res.Base)
	}
	if len(res.Hazards) != 0 {
		t.Errorf("hazards %v, want none", res.Hazards)
	}
	if _, err := os.Stat(out); !os.IsNotExist(err) {
		t.Errorf("%s was written (stat: %v)", out, err)
	}
	after, err := os.ReadFile(src)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(after, input) {
		t.Error("the input file changed")
	}
}

// madeDeletedSource returns the drawing of row: its fixture built in
// a temp dir, or its corpus file (the test skips without VSDX_CORPUS
// and fails when the named file is missing under it).
func madeDeletedSource(t *testing.T, row madeDeletedRow) string {
	t.Helper()
	if row.patch != nil {
		return vsdxtest.Patched(t, row.fixture, row.patch)
	}
	if row.fixture != "" {
		return vsdxtest.Fixture(t, row.fixture)
	}
	dir := corpusDir()
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	src := filepath.Join(dir, "repos", filepath.FromSlash(row.corpus))
	if _, err := os.Stat(src); err != nil {
		t.Fatalf("corpus file: %v", err)
	}
	return src
}

// madeDeletedSameRead checks that read --page page of
// the written output equals the input's, base aside.
func madeDeletedSameRead(t *testing.T, input []byte, out, page string) {
	t.Helper()
	written, err := os.ReadFile(out)
	if err != nil {
		t.Fatalf("read the output: %v", err)
	}
	want, err := read.Page(input, "BASE", page, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	got, err := read.Page(written, "BASE", page, read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(got, want) {
		t.Errorf("read of %s after the plan:\n%s\nwant the input's:\n%s", page, got, want)
	}
}
