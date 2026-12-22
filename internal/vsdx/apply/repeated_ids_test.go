package apply

import (
	"strings"
	"testing"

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
