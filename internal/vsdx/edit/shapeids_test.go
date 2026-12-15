package edit

import (
	"errors"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestNextShapeIDAboveNamed checks D11 at the allocator: the next ID
// is above every ID the page holds or names. v3-styles page0 holds
// shapes 1 to 4; a Connect row, a Sheet.N! formula reference or a
// RefBy of a shape naming a higher missing ID moves the next ID above
// it, and a Sheet.N! inside a string literal or a page reference
// (ThePage!) does not.
func TestNextShapeIDAboveNamed(t *testing.T) {
	width := "<Cell N='Width' V='1'/>"
	for _, c := range []struct {
		name, old, new string
		want           uint32
	}{
		{"nothing named", "", "", 5},
		{"connect to", "</Shapes>", "</Shapes><Connects><Connect FromSheet='1' FromCell='BeginX' ToSheet='9' ToCell='PinX'/></Connects>", 10},
		{"connect from", "</Shapes>", "</Shapes><Connects><Connect FromSheet='7' FromCell='BeginX' ToSheet='1' ToCell='PinX'/></Connects>", 8},
		{"connect below the highest", "</Shapes>", "</Shapes><Connects><Connect FromSheet='1' FromCell='BeginX' ToSheet='2' ToCell='PinX'/></Connects>", 5},
		{"formula", width, "<Cell N='Width' V='1' F='Sheet.20!Width*0.5'/>", 21},
		{"formula, two references", width, "<Cell N='Width' V='1' F='Sheet.30!Width+Sheet.8!Height'/>", 31},
		{"formula in a string", width, "<Cell N='Width' V='1' F='LEN(&quot;Sheet.40!Width&quot;)'/>", 5},
		{"formula ThePage", width, "<Cell N='Width' V='1' F='ThePage!PageWidth'/>", 5},
		{"formula Sheet.N past 32 bits", width, "<Cell N='Width' V='1' F='Sheet.4294967296!Width'/>", 5},
		{"refby shape", width, "<Cell N='Width' V='1'/><Trigger N='Tr'><RefBy T='Shape' ID='15'/></Trigger>", 16},
		{"refby page", width, "<Cell N='Width' V='1'/><Trigger N='Tr'><RefBy T='Page' ID='15'/></Trigger>", 5},
	} {
		t.Run(c.name, func(t *testing.T) {
			path := vsdxtest.Fixture(t, "v3-styles")
			if c.old != "" {
				path = vsdxtest.Patched(t, "v3-styles", map[string][2]string{"visio/pages/page1.xml": {c.old, c.new}})
			}
			w := mustBegin(t, path)
			id, err := w.NextShapeID("page0")
			if err != nil {
				t.Fatalf("NextShapeID: %v", err)
			}
			if id != c.want {
				t.Errorf("NextShapeID = %d, want %d", id, c.want)
			}
		})
	}
}

// TestShapeIDsExhaustedReason checks the refusal's wording and its
// "held by" or "named by" address: the shape holding the highest ID
// (the first of its ID when shared), or, when the highest is only
// named, the shape whose cell or Connect row names it. A shape
// inserted into a group is refused in the page's name.
func TestShapeIDsExhaustedReason(t *testing.T) {
	limit := "4294967295"
	for _, c := range []struct {
		name, old, new, parent, want string
	}{
		{"held", "<Shape ID='4'", "<Shape ID='" + limit + "'", "", "page0 has no shape ID above 4294967295 (held by page0/s4294967295)"},
		{"named by a connect", "</Shapes>", "</Shapes><Connects><Connect FromSheet='2' FromCell='BeginX' ToSheet='" + limit + "' ToCell='PinX'/></Connects>", "", "page0 has no shape ID above 4294967295 (named by page0/s2)"},
		{"named by a connect from", "</Shapes>", "</Shapes><Connects><Connect FromSheet='" + limit + "' FromCell='BeginX' ToSheet='3' ToCell='PinX'/></Connects>", "", "page0 has no shape ID above 4294967295 (named by page0/s3)"},
		{"named by a formula", "<Cell N='Width' V='1'/>", "<Cell N='Width' V='1' F='Sheet." + limit + "!Width'/>", "", "page0 has no shape ID above 4294967295 (named by page0/s1)"},
	} {
		t.Run(c.name, func(t *testing.T) {
			path := vsdxtest.Patched(t, "v3-styles", map[string][2]string{"visio/pages/page1.xml": {c.old, c.new}})
			w := mustBegin(t, path)
			_, err := w.InsertShape("page0", c.parent, goldenEmit(t, "rect.xml"))
			x, ok := errors.AsType[*ShapeIDsExhausted](err)
			if !ok {
				t.Fatalf("InsertShape error %v, want *ShapeIDsExhausted", err)
			}
			if got := x.Reason(); got != c.want {
				t.Errorf("Reason() = %q, want %q", got, c.want)
			}
		})
	}
	t.Run("into a group", func(t *testing.T) {
		path := vsdxtest.Patched(t, "v4-groups", map[string][2]string{"visio/pages/page1.xml": {"<Shape ID='21'", "<Shape ID='" + limit + "'"}})
		w := mustBegin(t, path)
		_, err := w.InsertShape("page0", "page0/s20", goldenEmit(t, "rect.xml"))
		x, ok := errors.AsType[*ShapeIDsExhausted](err)
		if !ok {
			t.Fatalf("InsertShape error %v, want *ShapeIDsExhausted", err)
		}
		if want := "page0 has no shape ID above 4294967295 (held by page0/s4294967295)"; x.Reason() != want {
			t.Errorf("Reason() = %q, want %q", x.Reason(), want)
		}
	})
}

// TestNoIDReuseAfterDelete checks that the allocator never hands out
// an ID a shape of the page held earlier in the transaction: insert,
// delete, insert gives 5 then 6 on v3-styles, and deleting the input's
// highest shape (4) does not free 4.
func TestNoIDReuseAfterDelete(t *testing.T) {
	rect := goldenEmit(t, "rect.xml")
	w := mustBegin(t, vsdxtest.Fixture(t, "v3-styles"))
	a, err := w.InsertShape("page0", "", rect)
	if err != nil || a != "page0/s5" {
		t.Fatalf("first InsertShape = %q, %v, want page0/s5", a, err)
	}
	if _, _, err := w.DeleteShape(a); err != nil {
		t.Fatal(err)
	}
	if _, _, err := w.DeleteShape("page0/s4"); err != nil {
		t.Fatal(err)
	}
	b, err := w.InsertShape("page0", "", rect)
	if err != nil || b != "page0/s6" {
		t.Errorf("second InsertShape = %q, %v, want page0/s6", b, err)
	}
}

// BenchmarkNextShapeIDCorpus measures the allocator on the largest
// corpus pages from a cold shape index (the cost an op that makes a
// shape pays once per page and plan): 60973.vsdx page7 (page3.xml,
// 194 kB, at the ID limit) and github260.vsdx page0 (156 kB). It
// skips without VSDX_CORPUS.
func BenchmarkNextShapeIDCorpus(b *testing.B) {
	dir := os.Getenv("VSDX_CORPUS")
	if dir == "" {
		b.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	diagram := filepath.Join(dir, "repos", "apache-poi", "test-data", "diagram")
	for _, c := range []struct{ name, file, page string }{
		{"60973-page7", "60973.vsdx", "page7"},
		{"github260-page0", "github260.vsdx", "page0"},
	} {
		b.Run(c.name, func(b *testing.B) {
			w, err := Begin(filepath.Join(diagram, c.file))
			if err != nil {
				b.Fatal(err)
			}
			b.Cleanup(func() { w.Tx().Rollback() })
			if _, err := w.NextShapeID(c.page); err != nil {
				if _, ok := errors.AsType[*ShapeIDsExhausted](err); !ok {
					b.Fatal(err)
				}
			}
			b.ReportAllocs()
			for b.Loop() {
				resetShapeIDs(w)
				if _, err := w.NextShapeID(c.page); err != nil {
					if _, ok := errors.AsType[*ShapeIDsExhausted](err); !ok {
						b.Fatal(err)
					}
				}
			}
		})
	}
}

// resetShapeIDs drops the workspace's cached shape indexes and ID
// records, so the next allocation builds them again from the page.
func resetShapeIDs(w *Workspace) {
	w.shapes = nil
	w.pageIDs = nil
}
