package ops_test

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// The object.duplicate tests. Visio is not available on the build
// machine: that Visio opens a drawing with a copy vsdx wrote is
// covered by docs/contract.md section 9's label, not by these tests;
// the copies are checked by read, by the integrity gate (unique IDs,
// Connects resolve) and by byte comparison with their originals.

// dupRun applies plan to path and returns the output path and the
// result's changed addresses (the "id" of each changed entry).
func dupRun(t *testing.T, path, plan string) (string, []string) {
	t.Helper()
	out := filepath.Join(t.TempDir(), "out.vsdx")
	res, err := apply.Run(path, parsePlan(t, plan), apply.Options{Out: out})
	if err != nil {
		t.Fatalf("Run(%s): %v", plan, err)
	}
	idRe := regexp.MustCompile(`"id":"([^"]+)"`)
	var ids []string
	for _, c := range res.Changed {
		if m := idRe.FindSubmatch(c); m != nil {
			ids = append(ids, string(m[1]))
		}
	}
	return out, ids
}

// idAttr matches a Shape's ID attribute, for comparing a copy's XML
// with its original's.
var idAttr = regexp.MustCompile(` ID='\d+'`)

// objectOrder returns the object addresses of page0 of path in paint
// order.
func objectOrder(t *testing.T, path string) []string {
	t.Helper()
	var out []string
	for _, o := range readPage(t, path).Objects {
		out = append(out, o.ID)
	}
	return out
}

// TestObjectDuplicateShape checks the plain shape row on V5: s1 (a
// glue target, with connection points) is copied as s10 (the page's
// largest shape ID is 6, but s4's glue names the absent s9, and new
// IDs are above every ID the page holds or names: ruling D11) right
// after s1 in paint order, byte for byte but
// its ID, with its name kept (Box.1); no Connect row names s10 (the
// connectors stay glued to s1 only); dx 36, dy 18 move the copy's box
// [108, 126, 72, 36] to [144, 144, 72, 36]; the alias names the copy
// for a later op (object.set name); changed lists the copy; and the
// output has no new integrity finding.
func TestObjectDuplicateShape(t *testing.T) {
	src := vsdxtest.Fixture(t, "v5-glue")
	out, changed := dupRun(t, src, `{"ops":[{"op":"object.duplicate","at":"page0/s1","as":"c","dx":36,"dy":18},{"op":"object.set","at":"$c","name":"Box copy"}]}`)
	if !slices.Equal(changed, []string{"page0/s10"}) {
		t.Errorf("changed = %v, want [page0/s10]", changed)
	}
	order := objectOrder(t, out)
	if len(order) < 2 || order[0] != "page0/s1" || order[1] != "page0/s10" {
		t.Errorf("paint order = %v, want page0/s1 then page0/s10", order)
	}
	page := readPage(t, out)
	c := page.Objects[findObject(t, page, "page0/s10")]
	checkBox(t, "copy", c.Box, [4]float64{144, 144, 72, 36})
	if c.Name != "Box copy" {
		t.Errorf("copy name = %q, want the alias's later name", c.Name)
	}
	o := page.Objects[findObject(t, page, "page0/s1")]
	checkBox(t, "original", o.Box, [4]float64{108, 126, 72, 36})
	for _, cn := range page.Connections {
		if cn.Connector == "page0/s10" || strings.Contains(cn.From, "s10") || strings.Contains(cn.To, "s10") {
			t.Errorf("a connection names the copy: %+v", cn)
		}
	}
	checkNoNewFindings(t, src, out)

	// Without an offset or a rename the copy is the original's bytes
	// but its ID, name included (Visio's renaming is not assumed).
	out2, _ := dupRun(t, src, `{"ops":[{"op":"object.duplicate","at":"page0/s1"}]}`)
	orig, cp := shapeXML(t, out2, "page0/s1"), shapeXML(t, out2, "page0/s10")
	if idAttr.ReplaceAllString(orig, "") != idAttr.ReplaceAllString(cp, "") {
		t.Errorf("copy differs from the original beyond its ID:\n%s\n%s", orig, cp)
	}
	if !strings.Contains(cp, "NameU='Box.1'") {
		t.Errorf("copy lost the original's name: %s", cp)
	}
}

// TestObjectDuplicateConnectorUnglued checks the connector row: a
// connector glued to shapes outside the copy is copied unglued, its
// ends where the original's are (V5 s3: from [180, 144] glued to s1,
// to [324, 144] glued to s2:1). With glue formulas (a connector added
// with point glue on V5, its ends PAR(PNT(Sheet.N!...)) and its
// triggers _XFTRIGGER(Sheet.N!...)), the copy keeps every value and
// drops those formulas, so it names neither glue target; the original
// keeps its glue.
func TestObjectDuplicateConnectorUnglued(t *testing.T) {
	src := vsdxtest.Fixture(t, "v5-glue")
	out, _ := dupRun(t, src, `{"ops":[{"op":"object.duplicate","at":"page0/s3"}]}`)
	page := readPage(t, out)
	c := page.Objects[findObject(t, page, "page0/s10")]
	if c.FromGlue != "" || c.ToGlue != "" {
		t.Errorf("copy glue = %q, %q, want free ends", c.FromGlue, c.ToGlue)
	}
	checkPt(t, "copy from", c.From, [2]float64{180, 144})
	checkPt(t, "copy to", c.To, [2]float64{324, 144})
	o := page.Objects[findObject(t, page, "page0/s3")]
	if o.FromGlue != "s1" || o.ToGlue != "s2:1" {
		t.Errorf("original glue = %q, %q, want s1, s2:1", o.FromGlue, o.ToGlue)
	}
	checkNoNewFindings(t, src, out)

	added, _ := dupRun(t, src, `{"ops":[{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:1","to_glue":"s2:1","as":"k"}]}`)
	before := shapeXML(t, added, "page0/s10")
	if !strings.Contains(before, "Sheet.1!") || !strings.Contains(before, "Sheet.2!") {
		t.Fatalf("the glued connector holds no glue formulas to rewrite: %s", before)
	}
	out2, _ := dupRun(t, added, `{"ops":[{"op":"object.duplicate","at":"page0/s10","as":"k2","dx":0,"dy":36}]}`)
	cp := shapeXML(t, out2, "page0/s11")
	if strings.Contains(cp, "Sheet.1!") || strings.Contains(cp, "Sheet.2!") {
		t.Errorf("copy still names a glue target: %s", cp)
	}
	page2 := readPage(t, out2)
	k := page2.Objects[findObject(t, page2, "page0/s10")]
	k2 := page2.Objects[findObject(t, page2, "page0/s11")]
	if k2.FromGlue != "" || k2.ToGlue != "" {
		t.Errorf("copy glue = %q, %q, want free", k2.FromGlue, k2.ToGlue)
	}
	if k.FromGlue != "s1:1" || k.ToGlue != "s2:1" {
		t.Errorf("original glue = %q, %q, want s1:1, s2:1", k.FromGlue, k.ToGlue)
	}
	from, _ := k.From[1].Float64()
	from2, _ := k2.From[1].Float64()
	if from2-from < 36-1e-6 || from2-from > 36+1e-6 {
		t.Errorf("copy from y %v, want the original's %v + 36", from2, from)
	}
	checkNoNewFindings(t, added, out2)
}

// dupGroupPlan builds, on a blank drawing, two rectangles a and b, a
// connector glued from a:2 to b:4, and a group g of the three
// (group.create binds each member's place to Sheet.<g>!Width*k and
// Height*k), then duplicates g as g2 moved down 144 pt.
const dupGroupPlan = `{"ops":[
	{"op":"object.add","at":"page0","geom":"rect","box":[72,72,72,36],"html":"<p>A</p>","as":"a"},
	{"op":"object.add","at":"page0","geom":"rect","box":[216,72,72,36],"html":"<p>B</p>","as":"b"},
	{"op":"object.add","at":"page0","kind":"connector","from_glue":"$a:2","to_glue":"$b:4","as":"k"},
	{"op":"group.create","at":["$a","$b","$k"],"as":"g"},
	{"op":"object.duplicate","at":"$g","as":"g2","dy":144}]}`

// TestObjectDuplicateGroup checks the group row: g (s4, holding s1,
// s2 and the connector s3) is copied as s5 holding s6, s7 and s8 in
// the same order, every member's Sheet.4! formula follows to
// Sheet.5!, the connector copy (s8) is glued to the copies (s6:2 and
// s7:4) through copied Connect rows and formulas naming Sheet.6 and
// Sheet.7, and nothing in the copy names an original's ID; the copy's
// members show the originals' boxes 144 pt lower, text kept; changed
// lists s5, s6, s7, s8; the original keeps its glue.
func TestObjectDuplicateGroup(t *testing.T) {
	out, changed := dupRun(t, vsdxtest.Blank(t), dupGroupPlan)
	if want := []string{"page0/s1", "page0/s2", "page0/s3", "page0/s4", "page0/s5", "page0/s6", "page0/s7", "page0/s8"}; !slices.Equal(changed, want) {
		t.Errorf("changed = %v, want %v", changed, want)
	}
	page := readPage(t, out)
	pairs := [][2]string{{"page0/s1", "page0/s6"}, {"page0/s2", "page0/s7"}}
	for _, p := range pairs {
		o, c := page.Objects[findObject(t, page, p[0])], page.Objects[findObject(t, page, p[1])]
		ob := numbers(t, o.Box)
		checkBox(t, p[1], c.Box, [4]float64{ob[0], ob[1] + 144, ob[2], ob[3]})
		if c.HTML != o.HTML || c.HTML == "" {
			t.Errorf("%s html = %q, want the original's %q", p[1], c.HTML, o.HTML)
		}
	}
	k2 := page.Objects[findObject(t, page, "page0/s8")]
	if k2.FromGlue != "s6:2" || k2.ToGlue != "s7:4" {
		t.Errorf("copy connector glue = %q, %q, want s6:2, s7:4", k2.FromGlue, k2.ToGlue)
	}
	k := page.Objects[findObject(t, page, "page0/s3")]
	if k.FromGlue != "s1:2" || k.ToGlue != "s2:4" {
		t.Errorf("original connector glue = %q, %q, want s1:2, s2:4", k.FromGlue, k.ToGlue)
	}
	cp := shapeXML(t, out, "page0/s5")
	for _, old := range []string{"Sheet.1!", "Sheet.2!", "Sheet.3!", "Sheet.4!"} {
		if strings.Contains(cp, old) {
			t.Errorf("the copy names an original through %s: %s", old, cp)
		}
	}
	for _, want := range []string{"Sheet.5!Width*", "Sheet.5!Height*", "Sheet.6!Connections.X2", "Sheet.7!Connections.X4"} {
		if !strings.Contains(cp, want) {
			t.Errorf("the copy lacks %s: %s", want, cp)
		}
	}
	checkNoNewFindings(t, vsdxtest.Blank(t), out)
}

// numbers returns the float values of a box or point.
func numbers(t *testing.T, ns []json.Number) []float64 {
	t.Helper()
	out := make([]float64, len(ns))
	for i, n := range ns {
		f, err := n.Float64()
		if err != nil {
			t.Fatalf("number %d: %v", i, err)
		}
		out[i] = f
	}
	return out
}

// TestObjectDuplicateMasterInstance checks the master row on V2: the
// instance s3 (master3, a group whose sub-shapes s4 and s5 carry
// MasterShape) is copied as s6 with s7 and s8, keeping Master='3' and
// MasterShape 6 and 7, so the copy reads master3 like the original;
// the sub-shape s4 alone is refused with the instance named.
func TestObjectDuplicateMasterInstance(t *testing.T) {
	src := vsdxtest.Fixture(t, "v2-master")
	out, changed := dupRun(t, src, `{"ops":[{"op":"object.duplicate","at":"page0/s3"}]}`)
	if !slices.Equal(changed, []string{"page0/s6", "page0/s7", "page0/s8"}) {
		t.Errorf("changed = %v, want [page0/s6 page0/s7 page0/s8]", changed)
	}
	cp := shapeXML(t, out, "page0/s6")
	for _, want := range []string{"ID='6'", "Master='3'", "ID='7' Type='Shape' MasterShape='6'", "ID='8' Type='Shape' MasterShape='7'"} {
		if !strings.Contains(cp, want) {
			t.Errorf("copy lacks %q: %s", want, cp)
		}
	}
	page := readPage(t, out)
	if o, c := page.Objects[findObject(t, page, "page0/s3")], page.Objects[findObject(t, page, "page0/s6")]; c.Master != o.Master || c.Master == "" {
		t.Errorf("copy master = %q, want the original's %q", c.Master, o.Master)
	}
	checkNoNewFindings(t, src, out)
	expectRefusal(t, src, `{"ops":[{"op":"object.duplicate","at":"page0/s4"}]}`, "at", "duplicate the instance page0/s3")
}

// TestObjectDuplicatePicture checks the picture row on V15: the
// picture s1 is copied as s4 sharing the original's media (the same
// r:id, no new relationship or media part), and the OLE object s2 is
// refused; the guide s3, whose style V15 lacks, is refused by the
// integrity gate (invalid_output), as a copy would add a defect.
func TestObjectDuplicatePicture(t *testing.T) {
	src := vsdxtest.Fixture(t, "v15-foreign")
	out, _ := dupRun(t, src, `{"ops":[{"op":"object.duplicate","at":"page0/s1","dx":72}]}`)
	orig, cp := shapeXML(t, out, "page0/s1"), shapeXML(t, out, "page0/s4")
	rid := regexp.MustCompile(`r:id='[^']+'`)
	if a, b := rid.FindString(orig), rid.FindString(cp); a == "" || a != b {
		t.Errorf("copy rel %q, original %q: want the same", b, a)
	}
	before, err := laws.Parts(src)
	if err != nil {
		t.Fatal(err)
	}
	after, err := laws.Parts(out)
	if err != nil {
		t.Fatal(err)
	}
	if len(before) != len(after) {
		t.Errorf("parts %d became %d: the copy must share its media", len(before), len(after))
	}
	for name, b := range before {
		if strings.HasSuffix(name, ".rels") && string(after[name]) != string(b) {
			t.Errorf("%s changed: the copy must reuse the relationship", name)
		}
	}
	page := readPage(t, out)
	if c := page.Objects[findObject(t, page, "page0/s4")]; c.Kind != "picture" {
		t.Errorf("copy kind = %q, want picture", c.Kind)
	}
	checkNoNewFindings(t, src, out)
	expectRefusal(t, src, `{"ops":[{"op":"object.duplicate","at":"page0/s2"}]}`, "at", "OLE object or ink")
	// The guide s3 refers to style 4, which V15 lacks: its copy carries
	// that unresolved style reference, the input's own defect (ruling
	// C17), reported as a hazard on the copy, new (ruling C21), naming s3.
	res, err := apply.Run(src, parsePlan(t, `{"ops":[{"op":"object.duplicate","at":"page0/s3"}]}`), apply.Options{DryRun: true})
	if err != nil {
		t.Fatalf("guide with a missing style: %v, want the copy to carry it", err)
	}
	carried := false
	for _, h := range res.Hazards {
		if h.Kind == "unresolved-style" && h.ID == "page0/s4" && h.New && strings.Contains(h.Detail, "page0/s4 has FillStyle 4") && strings.Contains(h.Detail, "copied from page0/s3") {
			carried = true
		}
	}
	if !carried {
		t.Errorf("guide with a missing style: hazards %+v, want unresolved-style on page0/s4, new true, copied from page0/s3", res.Hazards)
	}
}

// patchedPage builds the fixture name with its page1.xml passed
// through edit, returning the new drawing's path.
func patchedPage(t *testing.T, name string, edit func(string) string) string {
	t.Helper()
	return patchedDrawing(t, vsdxtest.Fixture(t, name), name, edit)
}

// patchedDrawing builds a copy of the drawing at src with its
// page1.xml passed through edit, written as name-patched.vsdx in a
// temporary directory, and returns its path.
func patchedDrawing(t testing.TB, src, name string, edit func(string) string) string {
	t.Helper()
	raw, err := laws.Parts(src)
	if err != nil {
		t.Fatal(err)
	}
	names := make([]string, 0, len(raw))
	for n := range raw {
		names = append(names, n)
	}
	slices.SortFunc(names, func(a, b string) int {
		// [Content_Types].xml goes first, the rest in name order.
		ca, cb := strings.Contains(a, "Content_Types"), strings.Contains(b, "Content_Types")
		switch {
		case ca && !cb:
			return -1
		case cb && !ca:
			return 1
		}
		return strings.Compare(a, b)
	})
	var members []opc.ZipMember
	for _, n := range names {
		body := string(raw[n])
		if strings.HasSuffix(n, "pages/page1.xml") {
			body = edit(body)
		}
		members = append(members, opc.ZipMember{Name: strings.TrimPrefix(n, "/"), Body: body})
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), name+"-patched.vsdx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// TestObjectDuplicateRefusals checks each document-dependent refusal
// of object.duplicate (operation_failed at at, the file untouched):
// a stencil's master shape (not a page shape) and a page address in
// a stencil; a container, and a group holding a
// container; a member of a container (Relationships DEPENDSON); a
// shape whose ID another shape of the page shares (V10 s7); a
// formula naming a shape by its name; control-handle glue to a shape
// outside the copy (V5 s6); an offset on a scaled page (V13). A
// missing shape is not_found and a duplicate with no offset on the
// scaled page is accepted (it writes no geometry of its own).
func TestObjectDuplicateRefusals(t *testing.T) {
	plan := func(at string) string { return `{"ops":[{"op":"object.duplicate","at":"` + at + `"}]}` }
	expectRefusal(t, vsdxtest.Fixture(t, "v12-stencil"), plan("master2/s1"), "at", "master2/s1 is not a page shape")
	expectRefusal(t, vsdxtest.Fixture(t, "v12-stencil"), plan("page0/s1"), "at", "page0/s1 is in a stencil")
	container := v1Structure(t, "Container", false)
	expectRefusal(t, container, plan("page0/s1"), "at", "page0/s1 is a container")
	member := patchedPage(t, "v1-minimal", func(p string) string {
		return strings.Replace(p, "<Cell N='ResizeMode' V='0'/>", "<Cell N='ResizeMode' V='0'/><Cell N='Relationships' V='0' F='SUM(DEPENDSON(4,Sheet.9!SheetRef))'/>", 1)
	})
	expectRefusal(t, member, plan("page0/s1"), "at", "in a container or list")
	expectRefusal(t, vsdxtest.Fixture(t, "v10-defects"), plan("page0/s7"), "at", "same ID")
	named := patchedPage(t, "v1-minimal", func(p string) string {
		return strings.Replace(p, "<Cell N='ResizeMode' V='0'/>", "<Cell N='ResizeMode' V='0'/><Cell N='TxtWidth' V='1' F='Rectangle!Width'/>", 1)
	})
	expectRefusal(t, named, plan("page0/s1"), "at", "TxtWidth F=Rectangle!Width")
	expectRefusal(t, vsdxtest.Fixture(t, "v5-glue"), plan("page0/s6"), "at", "FromCell Controls.Row_1")
	scaled := vsdxtest.Fixture(t, "v13-scale")
	expectRefusal(t, scaled, `{"ops":[{"op":"object.duplicate","at":"page0/s1","dx":10}]}`, "at", "drawing scale")
	dupRun(t, scaled, plan("page0/s1"))

	_, err := apply.Run(vsdxtest.Fixture(t, "v1-minimal"), parsePlan(t, plan("page0/s99")), apply.Options{DryRun: true})
	var ce *cli.Error
	if !errors.As(err, &ce) || ce.Code != cli.CodeNotFound || ce.Path != "ops[0].at" {
		t.Errorf("missing shape: %v, want not_found at ops[0].at", err)
	}
}

// TestObjectDuplicateIDsAcrossPlan checks the ID rule across a plan:
// two duplicates and an add in one plan take the next free IDs in
// order (V1 s1 then s2, s3, s4), each copy in front of what it
// copies, and an alias of a copy is a valid duplicate target.
func TestObjectDuplicateIDsAcrossPlan(t *testing.T) {
	src := vsdxtest.Fixture(t, "v1-minimal")
	out, changed := dupRun(t, src, `{"ops":[
		{"op":"object.duplicate","at":"page0/s1","as":"c1","dx":90},
		{"op":"object.duplicate","at":"$c1","as":"c2","dx":90},
		{"op":"object.add","at":"page0","geom":"rect","box":[0,0,10,10]}]}`)
	if !slices.Equal(changed, []string{"page0/s2", "page0/s3", "page0/s4"}) {
		t.Errorf("changed = %v, want s2, s3, s4", changed)
	}
	if got := objectOrder(t, out); !slices.Equal(got, []string{"page0/s1", "page0/s2", "page0/s3", "page0/s4"}) {
		t.Errorf("paint order = %v", got)
	}
	page := readPage(t, out)
	checkBox(t, "c2", page.Objects[findObject(t, page, "page0/s3")].Box, [4]float64{108 + 180, 126, 72, 36})
	checkNoNewFindings(t, src, out)
}

// TestObjectDuplicateUniqueID checks that a copied UniqueID is not
// kept: V1's s1 given a UniqueID is copied with a fresh GUID in
// Visio's braced upper-case form, the original keeps its own.
func TestObjectDuplicateUniqueID(t *testing.T) {
	const guid = "{D07D18AA-B3DF-4F86-A40E-D8D1164B8BD8}"
	src := patchedPage(t, "v1-minimal", func(p string) string {
		return strings.Replace(p, "<Shape ID='1' ", "<Shape ID='1' UniqueID='"+guid+"' ", 1)
	})
	out, _ := dupRun(t, src, `{"ops":[{"op":"object.duplicate","at":"page0/s1"}]}`)
	if orig := shapeXML(t, out, "page0/s1"); !strings.Contains(orig, guid) {
		t.Errorf("original lost its UniqueID: %s", orig)
	}
	cp := shapeXML(t, out, "page0/s2")
	m := regexp.MustCompile(`UniqueID='(\{[0-9A-F]{8}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{12}\})'`).FindStringSubmatch(cp)
	if m == nil || m[1] == guid {
		t.Errorf("copy UniqueID = %v, want a fresh GUID: %s", m, cp)
	}
}

// TestObjectDuplicateThenAdd checks the shape index after a copy of a
// shape that is not the last of its container: an object.add later
// in the plan still appends at the end of paint order (V5: s1 copied
// as s10 after s1, the added rect s11 after s6; 10, not 7, because
// s4's glue names the absent s9: ruling D11).
func TestObjectDuplicateThenAdd(t *testing.T) {
	src := vsdxtest.Fixture(t, "v5-glue")
	out, _ := dupRun(t, src, `{"ops":[{"op":"object.duplicate","at":"page0/s1"},{"op":"object.add","at":"page0","geom":"rect","box":[0,0,10,10]}]}`)
	want := []string{"page0/s1", "page0/s10", "page0/s2", "page0/s3", "page0/s4", "page0/s5", "page0/s6", "page0/s11"}
	if got := objectOrder(t, out); !slices.Equal(got, want) {
		t.Errorf("paint order = %v, want %v", got, want)
	}
}

// TestScalingObjectDuplicate checks the scaling rows of
// object.duplicate (laws.Scales: bytes and allocations at most 5.5
// times on 4 times the units; laws.TimeScales logs time): copying
// one shape of a page of n shapes (vsdxtest.Generated), and copying
// a group of n children (Generated's shapes and connectors wrapped in
// one group, so every copied ID, formula and inner Connect row is
// renumbered).
func TestScalingObjectDuplicate(t *testing.T) {
	run := func(src, at string) func() error {
		return func() error {
			w, err := edit.Begin(src)
			if err != nil {
				return err
			}
			defer w.Tx().Rollback()
			_, changed, _, _, err := (&ops.ObjectDuplicateSpec{At: at, DX: 18}).Run(w, map[string]string{}, "pt", ids.Fixed(1, time.Time{}))
			if err != nil {
				return err
			}
			if len(changed) == 0 {
				return errors.New("object.duplicate changed nothing")
			}
			return w.Verify()
		}
	}
	shape := func(n int) (func() error, error) {
		return run(vsdxtest.Generated(t, n), "page0/s1"), nil
	}
	laws.Scales(t, "vsdx object.duplicate shape", shape)
	laws.TimeScales(t, "vsdx object.duplicate shape", shape)
	group := func(n int) (func() error, error) {
		src := groupedGenerated(t, n)
		return run(src, "page0/s"+strconv.Itoa(2*n+1)), nil
	}
	laws.Scales(t, "vsdx object.duplicate group", group)
	laws.TimeScales(t, "vsdx object.duplicate group", group)
}

// groupedGenerated builds vsdxtest.Generated(n) with every shape of
// its page moved into one group, ID 2n+1 (above every ID the page
// has), whose box covers the grid, and returns its path. The Connect
// rows stay as they are: both ends of each are inside the group.
func groupedGenerated(t testing.TB, n int) string {
	t.Helper()
	gid := strconv.Itoa(2*n + 1)
	return patchedDrawing(t, vsdxtest.Generated(t, n), "grouped-"+strconv.Itoa(n), func(p string) string {
		head := "<Shapes>"
		i := strings.Index(p, head)
		j := strings.LastIndex(p, "</Shapes>")
		if i < 0 || j < i {
			t.Fatalf("generated page has no Shapes")
		}
		group := "<Shape ID='" + gid + "' Type='Group' LineStyle='3' FillStyle='3' TextStyle='3'>" +
			"<Cell N='PinX' V='38'/><Cell N='PinY' V='0'/><Cell N='Width' V='76'/><Cell N='Height' V='" + strconv.Itoa(n/50+2) + "'/>" +
			"<Cell N='LocPinX' V='38' F='Width*0.5'/><Cell N='LocPinY' V='0'/>" +
			"<Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/><Cell N='ResizeMode' V='0'/>" +
			"<Shapes>"
		return p[:i+len(head)] + group + p[i+len(head):j] + "</Shapes></Shape>" + p[j:]
	})
}
