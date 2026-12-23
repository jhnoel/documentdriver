package apply

import (
	"errors"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// unturned are the cells of a shape that is not rotated or flipped.
const unturned = "<Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/>"

// repeatedIDPage is v1-minimal with a group of ID gid whose one child
// has the ID of the page's first shape, 1, and cells bound to the
// group's size.
func repeatedIDPage(t *testing.T, gid string) string {
	t.Helper()
	ref := "Sheet." + gid + "!"
	return vsdxtest.Patched(t, "v1-minimal", map[string][2]string{"visio/pages/page1.xml": {"</Shape></Shapes>",
		"</Shape><Shape ID='" + gid + "' Type='Group'><Cell N='PinX' V='4'/><Cell N='PinY' V='5'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/>" +
			"<Cell N='LocPinX' V='1' F='Width*0.5'/><Cell N='LocPinY' V='0.5' F='Height*0.5'/>" + unturned + "<Shapes>" +
			"<Shape ID='1' Type='Shape'><Cell N='PinX' V='1' F='" + ref + "Width*0.5'/><Cell N='PinY' V='0.5' F='" + ref + "Height*0.5'/>" +
			"<Cell N='Width' V='2' F='" + ref + "Width*1'/><Cell N='Height' V='1' F='" + ref + "Height*1'/>" +
			"<Cell N='LocPinX' V='1' F='Width*0.5'/><Cell N='LocPinY' V='0.5' F='Height*0.5'/>" + unturned + "</Shape></Shapes></Shape></Shapes>"}})
}

// TestGroupChildRepeatedID checks that resizing and ungrouping a group
// act on its own child when the child's ID is also that of a shape
// before the group, or of the group itself: the other shape keeps its
// bytes and the child is written.
func TestGroupChildRepeatedID(t *testing.T) {
	for _, c := range []struct{ name, gid, plan, want string }{
		{"resize", "3", `{"ops":[{"op":"object.set","at":"page0/s3","box":[216,396,288,72]}]}`, "<Cell N='Width' V='4' F='Sheet.3!Width*1'/>"},
		{"ungroup", "3", `{"ops":[{"op":"group.ungroup","at":"page0/s3"}]}`, "<Shape ID='1' Type='Shape'><Cell N='PinX' V='4'/><Cell N='PinY' V='5'/>"},
		{"ungroup, the group's ID too", "1", `{"ops":[{"op":"group.ungroup","at":"page0/s1~2"}]}`, "<Shape ID='1' Type='Shape'><Cell N='PinX' V='4'/><Cell N='PinY' V='5'/>"},
	} {
		t.Run(c.name, func(t *testing.T) {
			in := repeatedIDPage(t, c.gid)
			res, out, err := runPlan(t, in, c.plan)
			if err != nil {
				t.Fatalf("apply: %v", err)
			}
			first, _, _ := strings.Cut(pageXMLOf(t, in), "</Shape>")
			page := pageXMLOf(t, out)
			if !strings.HasPrefix(page, first) {
				t.Errorf("the page's first shape changed: %s", page)
			}
			if !strings.Contains(page, c.want) {
				t.Errorf("the page has no %s: %s", c.want, page)
			}
			if last := string(res.Changed[len(res.Changed)-1]); !strings.Contains(last, `"page0/s1~2"`) {
				t.Errorf("changed %s, want page0/s1~2", last)
			}
		})
	}
}

// TestInstanceIDs checks the IDs of an instance of a group master: one
// run of new IDs for the group and its two sub-shapes, past an ID a
// deleted shape of the page holds, and a refusal when the run does not
// fit below 4294967295.
func TestInstanceIDs(t *testing.T) {
	const add = `{"ops":[{"op":"object.add","at":"page0","master":"master3","box":[100,100,80,40],"as":"n"}]}`
	const sub = "<Shape ID='4' Type='Shape' MasterShape='6'/>"
	for _, c := range []struct{ name, shape, alias, ids, refusal string }{
		{"after the highest", sub, "page0/s6", "6 7 8", ""},
		{"past a deleted shape", sub + "<Shape ID='7' Type='Shape' Del='1'/>", "page0/s8", "8 9 10", ""},
		{"the last three", strings.Replace(sub, "'4'", "'4294967292'", 1), "page0/s4294967293", "4294967293 4294967294 4294967295", ""},
		{"too few left", strings.Replace(sub, "'4'", "'4294967293'", 1), "", "", "page0 has no 3 shape IDs above 4294967293 (held by page0/s4294967293)"},
	} {
		t.Run(c.name, func(t *testing.T) {
			in := vsdxtest.Patched(t, "v2-master", map[string][2]string{"visio/pages/page1.xml": {sub, c.shape}})
			res, out, err := runPlan(t, in, add)
			if c.refusal != "" {
				ce, ok := errors.AsType[*cli.Error](err)
				if !ok || ce.Code != cli.CodeOperationFailed || ce.Message != c.refusal {
					t.Fatalf("got %v, want operation_failed: %s", err, c.refusal)
				}
				return
			}
			if err != nil {
				t.Fatalf("apply: %v", err)
			}
			if got := res.Aliases["n"]; got != c.alias {
				t.Errorf("new shape %s, want %s", got, c.alias)
			}
			page := pageXMLOf(t, out)
			for id := range strings.FieldsSeq(c.ids) {
				if n := strings.Count(page, "<Shape ID='"+id+"'"); n != 1 {
					t.Errorf("%d shapes have ID %s, want 1", n, id)
				}
			}
		})
	}
}

// TestInstanceAttributesEscaped checks that an instance stores the Type
// and ID of its master's shapes as attribute text, whatever characters
// they hold.
func TestInstanceAttributesEscaped(t *testing.T) {
	const odd = "a&apos; b=&apos;&lt;&amp;"
	in := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/masters/master1.xml": {"Type='Shape'", "Type='" + odd + "'"},
		"visio/masters/master2.xml": {"<Shape ID='6' NameU='Left' Name='Left' Type='Shape'", "<Shape ID='" + odd + "' NameU='Left' Name='Left' Type='" + odd + "'"},
	})
	for _, c := range []struct{ master, want string }{
		{"master2", " Type='" + odd + "' Master='2'>"},
		{"master3", " Type='" + odd + "' MasterShape='" + odd + "'"},
	} {
		_, out, err := runPlan(t, in, `{"ops":[{"op":"object.add","at":"page0","master":"`+c.master+`","box":[100,100,80,40]}]}`)
		if err != nil {
			t.Fatalf("%s: %v", c.master, err)
		}
		if page := pageXMLOf(t, out); !strings.Contains(page, c.want) {
			t.Errorf("%s: the page has no %s: %s", c.master, c.want, page)
		}
	}
}
