package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/repo"
	"github.com/jhnoel/documentdriver/internal/vsdx/integrity"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
)

// emptyRoot is the PageContents start tag of v1-minimal's page1.xml
// without its closing ">": the empty page rows close it in their own
// form.
const emptyRoot = "<PageContents xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships' xml:space='preserve'"

// emptyPagePatch returns the vsdxtest.Patched edit that replaces the
// whole root of v1-minimal's page1.xml (its one shape included) with
// root, so the page holds no Shapes element.
func emptyPagePatch(t *testing.T, root string) map[string][2]string {
	t.Helper()
	dir, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(filepath.Join(dir, "testdata", "vsdx", "v1-minimal", "visio", "pages", "page1.xml"))
	if err != nil {
		t.Fatal(err)
	}
	body := string(b)
	i := strings.Index(body, emptyRoot+">")
	if i < 0 {
		t.Fatalf("v1-minimal page1.xml has no %q", emptyRoot)
	}
	j := strings.LastIndex(body, "</PageContents>")
	if j < i {
		t.Fatal("v1-minimal page1.xml has no </PageContents>")
	}
	return map[string][2]string{"visio/pages/page1.xml": {body[i : j+len("</PageContents>")], root}}
}

// emptyPageRoots are the forms of a page part with no Shapes element:
// the empty-element root the corpus has (test1.vsdx page4,
// multipages2.vsdx pages 7 to 14), the same root written open, and a
// root holding only a Connects row naming sheet 7 (a dangling-connect
// defect), whose new shape takes ID 8 (ruling D11) and whose Shapes
// goes before the Connects (the schema's child order); and, for
// contrast, a page that has an empty Shapes (and one with an empty
// Connects as well, which a glued connector expands), which a plan
// that adds and deletes a shape must keep.
var emptyPageRoots = []struct {
	name, root, firstID string
}{
	{"empty element", emptyRoot + "/>", "page0/s1"},
	{"open element", emptyRoot + "></PageContents>", "page0/s1"},
	{"connects only", emptyRoot + "><Connects><Connect FromSheet='7' FromCell='BeginX' FromPart='9' ToSheet='7' ToCell='PinX' ToPart='3'/></Connects></PageContents>", "page0/s8"},
	{"empty Shapes kept", emptyRoot + "><Shapes/></PageContents>", "page0/s1"},
	{"empty Shapes and Connects kept", emptyRoot + "><Shapes/><Connects/></PageContents>", "page0/s1"},
}

// emptyPageAdds are the object.add plans of the empty page rows: each
// alias a is the first shape the page gets.
var emptyPageAdds = []struct{ name, plan string }{
	{"geom rect", `{"ops":[{"op":"object.add","at":"page0","as":"a","geom":"rect","box":[10,10,50,50]}]}`},
	{"geom ellipse with text", `{"ops":[{"op":"object.add","at":"page0","as":"a","geom":"ellipse","box":[10,10,50,50],"html":"<p>Hi</p>"}]}`},
	{"geom polyline", `{"ops":[{"op":"object.add","at":"page0","as":"a","geom":"polyline","points":[[10,10],[60,10],[60,60]]}]}`},
	{"connector", `{"ops":[{"op":"object.add","at":"page0","as":"a","kind":"connector","from":[10,10],"to":[100,100]}]}`},
	{"rect and connector glued to it", `{"ops":[
 {"op":"object.add","at":"page0","as":"a","geom":"rect","box":[10,10,50,50]},
 {"op":"object.add","at":"page0","as":"c","kind":"connector","from_glue":"$a:1","to":[300,300]}]}`},
	{"rects grouped and duplicated", `{"ops":[
 {"op":"object.add","at":"page0","as":"a","geom":"rect","box":[10,10,50,50]},
 {"op":"object.add","at":"page0","as":"b","geom":"rect","box":[100,10,50,50]},
 {"op":"group.create","at":["$a","$b"],"as":"g"},
 {"op":"object.duplicate","at":"$g","dx":10,"dy":200}]}`},
}

// TestObjectAddOnEmptyPage checks that object.add applies to a page
// whose part has no Shapes element (it failed with internal: the root
// was a declared container whose empty form changed): the alias names
// the page's first ID, read shows the new shape, the page part now
// holds a Shapes, and the output has no integrity finding the input
// lacked.
func TestObjectAddOnEmptyPage(t *testing.T) {
	for _, root := range emptyPageRoots {
		for _, add := range emptyPageAdds {
			t.Run(root.name+"/"+add.name, func(t *testing.T) {
				src := patchedV1(t, emptyPagePatch(t, root.root))
				res, out, err := runPlan(t, src, add.plan)
				if err != nil {
					t.Fatalf("apply: %v", err)
				}
				if got := res.Aliases["a"]; got != root.firstID {
					t.Errorf("alias a = %q, want %q", got, root.firstID)
				}
				written, err := os.ReadFile(out)
				if err != nil {
					t.Fatal(err)
				}
				page, err := read.PageModel(written, "page0", read.Options{})
				if err != nil {
					t.Fatalf("read the output: %v", err)
				}
				found := false
				for _, o := range page.Objects {
					found = found || o.ID == root.firstID
				}
				if !found {
					t.Errorf("read of the output shows no %s", root.firstID)
				}
				xml := pageXMLOf(t, out)
				shapes, connects := strings.Index(xml, "<Shapes>"), strings.Index(xml, "<Connects>")
				if shapes < 0 {
					t.Errorf("page1.xml has no <Shapes>:\n%s", xml)
				}
				if connects >= 0 && connects < shapes {
					t.Errorf("page1.xml has Connects before Shapes:\n%s", xml)
				}
				if added := addedFindings(t, src, out); len(added) != 0 {
					t.Errorf("integrity findings the input lacked: %v", added)
				}
			})
		}
	}
}

// TestGroupCreateOnEmptyPage checks that group.create naming shapes
// of an empty page is refused in agent terms (not_found, at the
// address), not as internal.
func TestGroupCreateOnEmptyPage(t *testing.T) {
	src := patchedV1(t, emptyPagePatch(t, emptyRoot+"/>"))
	_, _, err := runPlan(t, src, `{"ops":[{"op":"group.create","at":["page0/s1","page0/s2"]}]}`)
	var ce *cli.Error
	var errs cli.Errors
	switch {
	case errors.As(err, &ce):
	case errors.As(err, &errs) && len(errs) > 0:
		ce = errs[0]
	default:
		t.Fatalf("apply: %v, want a not_found error", err)
	}
	if ce.Code != cli.CodeNotFound {
		t.Errorf("code %s (%s), want %s", ce.Code, ce.Message, cli.CodeNotFound)
	}
}

// TestAddDeleteOnEmptyPageIsNoOp checks R2 on an empty page: adding a
// shape and deleting it writes nothing, so the Shapes element the add
// created goes with it (checkMadeDeleted).
func TestAddDeleteOnEmptyPageIsNoOp(t *testing.T) {
	for _, root := range emptyPageRoots {
		t.Run(root.name, func(t *testing.T) {
			checkMadeDeleted(t, madeDeletedRow{
				name: "object.add/delete on an empty page", fixture: "v1-minimal",
				patch: emptyPagePatch(t, root.root),
				plan: `{"ops":[
 {"op":"object.add","at":"page0","as":"a","geom":"rect","box":[10,10,50,50]},
 {"op":"object.add","at":"page0","as":"c","kind":"connector","from_glue":"$a:1","to":[300,300]},
 {"op":"object.delete","at":"$c"},
 {"op":"object.delete","at":"$a"}]}`,
			})
		})
	}
}

// patchedV1 builds v1-minimal with patch applied (vsdxtest.Patched).
func patchedV1(t *testing.T, patch map[string][2]string) string {
	t.Helper()
	return madeDeletedSource(t, madeDeletedRow{fixture: "v1-minimal", patch: patch})
}

// addedFindings returns the integrity findings of the drawing at out
// that the drawing at src does not have.
func addedFindings(t *testing.T, src, out string) []integrity.Finding {
	t.Helper()
	before := findingsOf(t, src)
	known := map[integrity.Finding]bool{}
	for _, f := range before {
		known[f] = true
	}
	var added []integrity.Finding
	for _, f := range findingsOf(t, out) {
		if !known[f] {
			added = append(added, f)
		}
	}
	return added
}

// findingsOf returns every integrity finding of the drawing at path.
func findingsOf(t *testing.T, path string) []integrity.Finding {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer func() {
		if err := p.Close(); err != nil {
			t.Error(err)
		}
	}()
	fs, err := integrity.Check(p)
	if err != nil {
		t.Fatal(err)
	}
	return fs
}
