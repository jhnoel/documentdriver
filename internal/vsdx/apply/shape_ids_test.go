package apply

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// danglingConnect is a Connect row gluing shape 1 to shape 11, which
// the page does not hold (the dangling-connect defect).
const danglingConnect = "<Connect FromSheet='1' FromCell='BeginX' FromPart='9' ToSheet='11' ToCell='PinX' ToPart='3'/>"

// shape10 is a shape with ID 10 whose Width cell carries the
// formula %s (none when empty): appended to v3-styles page1 (shapes 1
// to 4) it makes 10 the page's highest shape ID.
const shape10 = "<Shape ID='10' Type='Shape' LineStyle='3' FillStyle='0' TextStyle='0'><Cell N='PinX' V='2'/><Cell N='PinY' V='5'/><Cell N='Width' V='1'%s/><Cell N='Height' V='0.5'/><Cell N='LocPinX' V='0.5'/><Cell N='LocPinY' V='0.25'/></Shape>"

// highest10 builds v3-styles with shape10 appended to page1 (its
// Width formula f, none when empty) and, when connect is set,
// a Connects element after the shapes: the page of the D11 rows.
func highest10(t *testing.T, f, connect string) string {
	t.Helper()
	attr := ""
	if f != "" {
		attr = " F='" + f + "'"
	}
	tail := "</Shapes>"
	if connect != "" {
		tail = "</Shapes><Connects>" + connect + "</Connects>"
	}
	return vsdxtest.Patched(t, "v3-styles", map[string][2]string{
		"visio/pages/page1.xml": {"</Shapes>", fmt.Sprintf(shape10, attr) + tail},
	})
}

// runPlan parses and applies the plan text to path, writing to a
// temporary out file, and returns the result, the out path and the
// error.
func runPlan(t *testing.T, path, planText string) (*plan.Result, string, error) {
	t.Helper()
	parsed, errs := ops.ParsePlan([]byte(planText))
	if len(errs) != 0 {
		t.Fatalf("plan: %v", errs)
	}
	out := filepath.Join(t.TempDir(), "out.vsdx")
	res, err := Run(path, parsed, Options{Out: out})
	return res, out, err
}

// pageXMLOf returns page1.xml of the drawing at path.
func pageXMLOf(t *testing.T, path string) string {
	t.Helper()
	pkg, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	part, err := pkg.Part("visio/pages/page1.xml")
	if err != nil {
		t.Fatal(err)
	}
	body, err := part.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	return string(body)
}

// TestNewIDAboveNamed checks D11's allocation rule: a new shape's ID
// is above every ID the page holds or names. On a page whose highest
// shape is 10 and which names a missing shape 11 (a Connect row, or a
// Sheet.11! formula reference in any letter case), every op that makes
// a shape takes 12, the reference stays dangling (the Connect row
// still names 11) and the result shows no new hazard; on fixture V5,
// whose glue names the absent s9 above its highest shape 6, the new
// shape is s10 and read's hazard on the glued connector is the
// input's. A Sheet.N! inside a formula's string literal is not a
// reference and does not count.
func TestNewIDAboveNamed(t *testing.T) {
	add := `{"ops":[{"op":"object.add","at":"page0","geom":"rect","pin":[100,100],"as":"n"}]}`
	group := `{"ops":[{"op":"group.create","at":["page0/s1","page0/s2"],"as":"n"}]}`
	dup := `{"ops":[{"op":"object.duplicate","at":"page0/s2","as":"n"}]}`
	for _, c := range []struct {
		name, f, connect, plan, want string
	}{
		{"connect object.add", "", danglingConnect, add, "page0/s12"},
		{"connect group.create", "", danglingConnect, group, "page0/s12"},
		{"connect object.duplicate", "", danglingConnect, dup, "page0/s12"},
		{"formula object.add", "Sheet.11!Width", "", add, "page0/s12"},
		{"formula group.create", "Sheet.11!Width", "", group, "page0/s12"},
		{"formula object.duplicate", "Sheet.11!Width", "", dup, "page0/s12"},
		{"formula lower case", "2*sheet.11!Width", "", add, "page0/s12"},
		{"formula in a string literal", "LEN(&quot;Sheet.40!Width&quot;)", "", add, "page0/s11"},
		{"no dangling reference", "", "", add, "page0/s11"},
	} {
		t.Run(c.name, func(t *testing.T) {
			in := highest10(t, c.f, c.connect)
			res, out, err := runPlan(t, in, c.plan)
			if err != nil {
				t.Fatalf("apply: %v", err)
			}
			if got := res.Aliases["n"]; got != c.want {
				t.Errorf("new shape %s, want %s", got, c.want)
			}
			for _, h := range res.Hazards {
				if h.New {
					t.Errorf("new hazard %+v", h)
				}
			}
			if c.connect == "" {
				return
			}
			if !strings.Contains(pageXMLOf(t, out), "ToSheet='11'") {
				t.Error("the Connect row naming 11 is gone")
			}
		})
	}
	// Fixture V5: shapes 1 to 6, and s4's end glued to the absent s9,
	// which read shows as a hazard on s4. The new shape is s10, the
	// glue still names 9, and the hazard is the input's.
	t.Run("v5-glue dangling glue", func(t *testing.T) {
		in := vsdxtest.Fixture(t, "v5-glue")
		res, out, err := runPlan(t, in, add)
		if err != nil {
			t.Fatalf("apply: %v", err)
		}
		if got := res.Aliases["n"]; got != "page0/s10" {
			t.Errorf("new shape %s, want page0/s10", got)
		}
		var onS4 []plan.Hazard
		for _, h := range res.Hazards {
			if h.New {
				t.Errorf("new hazard %+v", h)
			}
			if h.ID == "page0/s4" {
				onS4 = append(onS4, h)
			}
		}
		if len(onS4) != 1 {
			t.Errorf("hazards %+v, want the input's one on page0/s4", res.Hazards)
		}
		if !strings.Contains(pageXMLOf(t, out), "ToSheet='9'") {
			t.Error("the Connect row naming 9 is gone")
		}
	})
}

// TestNoIDReuseInPlan checks that a plan never gives a new shape an ID
// a shape of the page held earlier in the same plan: add, delete,
// add takes a second, higher ID, and so does an add after deleting the
// input's highest shape.
func TestNoIDReuseInPlan(t *testing.T) {
	in := vsdxtest.Fixture(t, "v3-styles")
	for _, c := range []struct {
		name, plan string
		want       map[string]string
	}{
		{"add delete add", `{"ops":[
			{"op":"object.add","at":"page0","geom":"rect","pin":[100,100],"as":"a"},
			{"op":"object.delete","at":"$a"},
			{"op":"object.add","at":"page0","geom":"rect","pin":[100,100],"as":"b"}]}`,
			map[string]string{"b": "page0/s6"}},
		{"delete the highest then add", `{"ops":[
			{"op":"object.delete","at":"page0/s4"},
			{"op":"object.add","at":"page0","geom":"rect","pin":[100,100],"as":"b"}]}`,
			map[string]string{"b": "page0/s5"}},
		{"group, ungroup, add", `{"ops":[
			{"op":"group.create","at":["page0/s1","page0/s2"],"as":"g"},
			{"op":"group.ungroup","at":"$g"},
			{"op":"object.add","at":"page0","geom":"rect","pin":[100,100],"as":"b"}]}`,
			map[string]string{"b": "page0/s6"}},
	} {
		t.Run(c.name, func(t *testing.T) {
			res, _, err := runPlan(t, in, c.plan)
			if err != nil {
				t.Fatalf("apply: %v", err)
			}
			for k, v := range c.want {
				if got := res.Aliases[k]; got != v {
					t.Errorf("alias %s = %s, want %s", k, got, v)
				}
			}
		})
	}
}

// TestNamedLimit checks the refusal when the page's highest ID is one
// it only names: a Connect row naming 4294967295 leaves no ID above
// it, and the message names the shape whose row names it.
func TestNamedLimit(t *testing.T) {
	in := highest10(t, "", strings.Replace(danglingConnect, "ToSheet='11'", "ToSheet='4294967295'", 1))
	_, out, err := runPlan(t, in, `{"ops":[{"op":"object.add","at":"page0","geom":"rect","pin":[100,100]}]}`)
	ce, ok := errors.AsType[*cli.Error](err)
	if !ok {
		t.Fatalf("error %v, want a *cli.Error", err)
	}
	want := "page0 has no shape ID above 4294967295 (named by page0/s1)"
	if ce.Code != cli.CodeOperationFailed || ce.Path != "ops[0]" || ce.Message != want {
		t.Errorf("got %s at %q: %q, want operation_failed at ops[0]: %q", ce.Code, ce.Path, ce.Message, want)
	}
	if _, statErr := os.Stat(out); !errors.Is(statErr, os.ErrNotExist) {
		t.Error("a refused op wrote its out file")
	}
}

// TestShapeIDLimitCorpus checks the D11 rows on 60973.vsdx under the
// rule that a deleted master sub-shape holds no ID (83dec49, hunt3
// finding 1): page4 (visio/pages/page2.xml) holds ID 4294967295 only
// in Visio's Shape Del='1' markers, and its live shapes go up to 859,
// so object.add, group.create and object.duplicate there apply and
// give the new shape 860, one past the largest live ID. No corpus page
// has a live shape holding 4294967295, so the refusal at the limit is
// covered by the fixture test TestShapeIDsExhausted. An object.add on
// page0 of the same drawing applies too. It skips without
// VSDX_CORPUS; with it set, a missing file fails.
func TestShapeIDLimitCorpus(t *testing.T) {
	dir := os.Getenv("VSDX_CORPUS")
	if dir == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	in := filepath.Join(dir, "repos", "apache-poi", "test-data", "diagram", "60973.vsdx")
	data, err := os.ReadFile(in)
	if err != nil {
		t.Fatalf("corpus file: %v", err)
	}
	page := string(sweepPart(data, "/visio/pages/page2.xml"))
	for _, s := range []string{"<Shape Del='1' MasterShape='8' ID='4294967295'/>", "ID='859'"} {
		if !strings.Contains(page, s) {
			t.Fatalf("page4 no longer holds %s: the rows below assume it", s)
		}
	}
	for _, c := range []struct{ name, plan string }{
		{"object.add", `{"ops":[{"op":"object.add","at":"page4","geom":"rect","pin":[100,100],"as":"n"}]}`},
		{"group.create", `{"ops":[{"op":"group.create","at":["page4/s847","page4/s526"],"as":"n"}]}`},
		{"object.duplicate", `{"ops":[{"op":"object.duplicate","at":"page4/s847","as":"n"}]}`},
	} {
		t.Run(c.name, func(t *testing.T) {
			res, _, err := runPlan(t, in, c.plan)
			if err != nil {
				t.Fatalf("apply: %v", err)
			}
			if got := res.Aliases["n"]; got != "page4/s860" {
				t.Errorf("new shape %q, want page4/s860 (one past the largest live ID, 859)", got)
			}
		})
	}
	t.Run("another page", func(t *testing.T) {
		res, _, err := runPlan(t, in, `{"ops":[{"op":"object.add","at":"page0","geom":"rect","pin":[100,100],"as":"n"}]}`)
		if err != nil {
			t.Fatalf("apply: %v", err)
		}
		if !strings.HasPrefix(res.Aliases["n"], "page0/s") {
			t.Errorf("new shape %q, want one on page0", res.Aliases["n"])
		}
	})
}
