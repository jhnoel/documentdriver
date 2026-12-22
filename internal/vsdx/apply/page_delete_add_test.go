package apply

import (
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// runPagePlan applies the plan text to fixture v8-pages (page0 in page1.xml,
// page1 in page2.xml, page3 in page3.xml) and returns the result and the
// written file's path.
func runPagePlan(t *testing.T, text string) (*plan.Result, string) {
	t.Helper()
	p, errs := ops.ParsePlan([]byte(text))
	if len(errs) != 0 {
		t.Fatal(errs)
	}
	out := filepath.Join(t.TempDir(), "out.vsdx")
	res, err := Run(vsdxtest.Fixture(t, "v8-pages"), p, Options{Out: out})
	if err != nil {
		t.Fatal(err)
	}
	return res, out
}

// pageNames returns the names of the pages of the drawing at path, in
// document order, and its page contents parts.
func pageNames(t *testing.T, path string) (names, parts []string) {
	t.Helper()
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	sum, err := read.Document(b, "")
	if err != nil {
		t.Fatal(err)
	}
	for _, p := range sum.Pages {
		names = append(names, p.Name)
	}
	pkg, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	for _, n := range pkg.Names() {
		if ok, err := filepath.Match("/visio/pages/page[0-9].xml", n); err != nil {
			t.Fatal(err)
		} else if ok {
			parts = append(parts, n)
		}
	}
	if err := pkg.Close(); err != nil {
		t.Fatal(err)
	}
	slices.Sort(parts)
	return names, parts
}

// TestPageDeleteThenAdd checks that a plan that deletes a page and then
// adds pages gives each new page a part of its own, never the deleted
// page's part name.
func TestPageDeleteThenAdd(t *testing.T) {
	res, out := runPagePlan(t, `{"ops":[
 {"op":"page.delete","at":"page1"},
 {"op":"page.add","name":"One","as":"a"},
 {"op":"object.add","at":"$a","geom":"rect","box":[10,10,50,50]},
 {"op":"page.add","name":"Two"}]}`)
	if !slices.Equal(res.Deleted, []string{"page1"}) {
		t.Errorf("deleted = %v, want [page1]", res.Deleted)
	}
	names, parts := pageNames(t, out)
	if !slices.Contains(names, "One") || !slices.Contains(names, "Two") || len(names) != 4 {
		t.Errorf("pages %q, want four with One and Two", names)
	}
	want := []string{"/visio/pages/page1.xml", "/visio/pages/page3.xml", "/visio/pages/page4.xml", "/visio/pages/page5.xml"}
	if !slices.Equal(parts, want) {
		t.Errorf("page parts %q, want %q", parts, want)
	}
}

// TestPageMadeDeletedThenAdd checks that the part name of a page the
// plan itself made and deleted is free again.
func TestPageMadeDeletedThenAdd(t *testing.T) {
	_, out := runPagePlan(t, `{"ops":[
 {"op":"page.add","name":"One","as":"a"},
 {"op":"page.delete","at":"$a"},
 {"op":"page.add","name":"Two"}]}`)
	_, parts := pageNames(t, out)
	want := []string{"/visio/pages/page1.xml", "/visio/pages/page2.xml", "/visio/pages/page3.xml", "/visio/pages/page4.xml"}
	if !slices.Equal(parts, want) {
		t.Errorf("page parts %q, want %q", parts, want)
	}
}
