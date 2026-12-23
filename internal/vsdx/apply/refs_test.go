package apply

import (
	"bytes"
	"encoding/json"
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// partsOf returns the parts of the drawing at path, the key each part's
// name.
func partsOf(t *testing.T, path string) map[string][]byte {
	t.Helper()
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatalf("parts of %s: %v", path, err)
	}
	return parts
}

// holds checks that part of parts contains each text of want and none
// of gone.
func holds(t *testing.T, parts map[string][]byte, part string, want, gone []string) {
	t.Helper()
	body, ok := parts[part]
	if !ok {
		t.Fatalf("no part %s", part)
	}
	for _, s := range want {
		if !bytes.Contains(body, []byte(s)) {
			t.Errorf("%s lacks %q:\n%s", part, s, body)
		}
	}
	for _, s := range gone {
		if bytes.Contains(body, []byte(s)) {
			t.Errorf("%s still holds %q:\n%s", part, s, body)
		}
	}
}

// changedParts returns the names of the parts that differ between two
// drawings, added and removed ones included.
func changedParts(a, b map[string][]byte) map[string]bool {
	out := map[string]bool{}
	for name, body := range a {
		if other, ok := b[name]; !ok || !bytes.Equal(body, other) {
			out[name] = true
		}
	}
	for name := range b {
		if _, ok := a[name]; !ok {
			out[name] = true
		}
	}
	return out
}

// TestDeletedShapeTakesItsComment checks that object.delete removes the
// comment, the data link, the validation issue and the RefBy of the
// deleted shape and nothing else those parts hold.
func TestDeletedShapeTakesItsComment(t *testing.T) {
	src := vsdxtest.Fixture(t, "v20-refs")
	res, out, err := runPlan(t, src, `{"ops":[{"op":"object.delete","at":"page0/s6"}]}`)
	if err != nil {
		t.Fatal(err)
	}
	if got := strings.Join(res.Deleted, " "); got != "page0/s6" {
		t.Errorf("deleted %s, want page0/s6", got)
	}
	parts := partsOf(t, out)
	holds(t, parts, "/visio/comments.xml", []string{"about the page", "about the group", "on page 2"}, []string{"about box 6"})
	holds(t, parts, "/visio/data/recordsets.xml", []string{"RowID='2'"}, []string{"RowID='1'"})
	holds(t, parts, "/visio/validation.xml", []string{"Issue ID='2'"}, []string{"Issue ID='1'"})
	holds(t, parts, "/visio/pages/pages.xml", []string{"<Trigger N='RecalcColor'"}, []string{"RefBy"})
	changed := changedParts(partsOf(t, src), parts)
	for _, name := range []string{"/visio/comments.xml", "/visio/data/recordsets.xml", "/visio/validation.xml", "/visio/pages/pages.xml", "/visio/pages/page1.xml"} {
		delete(changed, name)
	}
	if len(changed) != 0 {
		t.Errorf("other parts changed: %v", changed)
	}
}

// TestNewShapeTakesNoNamedID checks that a new shape never takes an ID
// something outside its page still names: a formula and a hyperlink of
// another page (page1/s4, deleted by an earlier plan), or a comment.
func TestNewShapeTakesNoNamedID(t *testing.T) {
	const add = `{"ops":[{"op":"object.add","at":"page1","geom":"rect","box":[10,10,50,50],"as":"n"}]}`
	_, deleted, err := runPlan(t, vsdxtest.Fixture(t, "v20-refs"), `{"ops":[{"op":"object.delete","at":"page1/s4"}]}`)
	if err != nil {
		t.Fatal(err)
	}
	commented := vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/comments.xml": {"ShapeID='4'", "ShapeID='9'"},
	})
	for _, c := range []struct{ name, src, want string }{
		{"another page's formula", deleted, "page1/s5"},
		{"a comment", commented, "page1/s10"},
	} {
		res, _, err := runPlan(t, c.src, add)
		if err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		if got := res.Aliases["n"]; got != c.want {
			t.Errorf("%s: the new shape is %s, want %s", c.name, got, c.want)
		}
	}
}

// TestNewPageTakesNoNamedID checks that a new page does not take the ID of
// a page that is gone but that a comment still names.
func TestNewPageTakesNoNamedID(t *testing.T) {
	src := vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/comments.xml": {"PageID='1'", "PageID='7'"},
	})
	res, _, err := runPlan(t, src, `{"ops":[{"op":"page.add","name":"New","as":"n"}]}`)
	if err != nil {
		t.Fatal(err)
	}
	if got := res.Aliases["n"]; got != "page8" {
		t.Errorf("the new page is %s, want page8", got)
	}
}

// TestUngroupKeepsTheComment checks that group.ungroup refuses a group
// that has a comment and takes one without.
func TestUngroupKeepsTheComment(t *testing.T) {
	const plan = `{"ops":[{"op":"group.ungroup","at":"page0/s3"}]}`
	expectApplyRefusal(t, vsdxtest.Fixture(t, "v20-refs"), plan, "at", "page0/s3 has a comment")
	src := vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/comments.xml": {"PageID='0' ShapeID='3'", "PageID='0'"},
	})
	if _, _, err := runPlan(t, src, plan); err != nil {
		t.Errorf("a group without a comment: %v", err)
	}
}

// TestDeleteWithBrokenComments checks that a comments part that is not
// well formed, a defect the drawing already has, blocks no deletion and
// stays as it is.
func TestDeleteWithBrokenComments(t *testing.T) {
	src := vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/comments.xml": {"</CommentList>", ""},
	})
	_, out, err := runPlan(t, src, `{"ops":[{"op":"object.delete","at":"page0/s6"}]}`)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(partsOf(t, src)["/visio/comments.xml"], partsOf(t, out)["/visio/comments.xml"]) {
		t.Error("the comments part changed")
	}
}

// inPackage checks that the drawing at path has the parts of want and none
// of gone.
func inPackage(t *testing.T, path string, want, gone []string) {
	t.Helper()
	parts := partsOf(t, path)
	for _, name := range want {
		if _, ok := parts[name]; !ok {
			t.Errorf("%s went", name)
		}
	}
	for _, name := range gone {
		if _, ok := parts[name]; ok {
			t.Errorf("%s is still in the file", name)
		}
	}
}

// TestDeletedPageReleasesItsParts checks that page.delete takes the page's
// picture, embedded document and relationships with it, and what names the
// page by ID, and that a part something else uses stays: a picture of
// another page, or one a part the package does not reach refers to.
func TestDeletedPageReleasesItsParts(t *testing.T) {
	const (
		plan    = `{"ops":[{"op":"page.delete","at":"page1"}]}`
		picture = "/visio/media/image1.png"
		object  = "/visio/embeddings/oleObject1.bin"
	)
	_, out, err := runPlan(t, vsdxtest.Fixture(t, "v20-refs"), plan)
	if err != nil {
		t.Fatal(err)
	}
	inPackage(t, out, []string{"/visio/media/image2.png"}, []string{picture, object, "/visio/pages/page2.xml", "/visio/pages/_rels/page2.xml.rels"})
	parts := partsOf(t, out)
	holds(t, parts, "/visio/comments.xml", []string{"about box 6", "about the page"}, []string{"on page 2"})
	holds(t, parts, "/visio/data/recordsets.xml", []string{"RowID='1'"}, []string{"RowID='2'"})
	holds(t, parts, "/visio/validation.xml", []string{"Issue ID='1'"}, []string{"Issue ID='2'"})
	holds(t, parts, "/visio/windows.xml", []string{"Page='0'"}, []string{"Page='1'"})
	holds(t, parts, "/visio/document.xml", []string{"<PublishedPage ID='0'/>"}, []string{"<PublishedPage ID='1'/>"})

	_, out, err = runPlan(t, vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/pages/_rels/page3.xml.rels": {"image2.png", "image1.png"},
	}), plan)
	if err != nil {
		t.Fatal(err)
	}
	inPackage(t, out, []string{picture}, []string{object})

	stray := laws.WithParts(t, vsdxtest.Fixture(t, "v20-refs"), map[string]string{
		"visio/stray.xml":            "<stray/>",
		"visio/_rels/stray.xml.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="urn:t" Target="media/image1.png"/></Relationships>`,
	})
	if _, out, err = runPlan(t, stray, plan); err != nil {
		t.Fatal(err)
	}
	inPackage(t, out, []string{picture}, []string{object})
}

// TestPageDeleteKeepsPartsItCannotJudge checks that no picture goes when a
// relationships part cannot be read: it may name the picture.
func TestPageDeleteKeepsPartsItCannotJudge(t *testing.T) {
	src := vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/pages/_rels/page3.xml.rels": {"</Relationships>", ""},
	})
	_, out, err := runPlan(t, src, `{"ops":[{"op":"page.delete","at":"page1"}]}`)
	if err != nil {
		t.Fatal(err)
	}
	inPackage(t, out, []string{"/visio/media/image1.png", "/visio/embeddings/oleObject1.bin"}, []string{"/visio/pages/page2.xml"})
}

// TestDeletedObjectReleasesItsDocument checks that object.delete takes an
// embedded document with it, and that a relationship another shape of the
// page uses stays.
func TestDeletedObjectReleasesItsDocument(t *testing.T) {
	const (
		plan   = `{"ops":[{"op":"object.delete","at":"page1/s2"}]}`
		object = "/visio/embeddings/oleObject1.bin"
	)
	_, out, err := runPlan(t, vsdxtest.Fixture(t, "v20-refs"), plan)
	if err != nil {
		t.Fatal(err)
	}
	inPackage(t, out, []string{"/visio/media/image1.png"}, []string{object})
	holds(t, partsOf(t, out), "/visio/pages/_rels/page2.xml.rels", []string{"rId1"}, []string{"rId2"})
	_, out, err = runPlan(t, vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/pages/page2.xml": {"r:id='rId1'", "r:id='rId2'"},
	}), plan)
	if err != nil {
		t.Fatal(err)
	}
	inPackage(t, out, []string{object}, nil)
}

// changedText returns the text of the changed units of a result.
func changedText(t *testing.T, res *plan.Result) string {
	t.Helper()
	var ids []string
	for _, raw := range res.Changed {
		var u struct {
			ID string `json:"id"`
		}
		if err := json.Unmarshal(raw, &u); err != nil {
			t.Fatal(err)
		}
		ids = append(ids, u.ID)
	}
	return strings.Join(ids, " ")
}

// deadRefs returns the dead-reference hazards of a result, one a line.
func deadRefs(t *testing.T, res *plan.Result) string {
	t.Helper()
	var out []string
	for _, h := range res.Hazards {
		if h.Kind == "dead-reference" {
			if !h.New {
				t.Errorf("%s: not new", h.ID)
			}
			out = append(out, h.ID+": "+h.Detail)
		}
	}
	return strings.Join(out, "\n")
}

// TestRenamedPageIsFollowed checks that page.rename rewrites every
// formula and hyperlink that names the page, wherever it is and however
// the name is written, and nothing else: not a hyperlink to another file
// with a page of that name.
func TestRenamedPageIsFollowed(t *testing.T) {
	src := vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/document.xml": {"<Cell N='LineWeight' V='0.01041666666666667'/>", "<Cell N='LineWeight' V='0.01041666666666667' F='Pages[PAGE-2]!PageWidth'/>"},
	})
	res, out, err := runPlan(t, src, `{"ops":[{"op":"page.rename","at":"page1","name":"It's [2]"}]}`)
	if err != nil {
		t.Fatal(err)
	}
	if got := changedText(t, res); got != "page1 page0/s2 page2/s1 page0" {
		t.Errorf("changed %s", got)
	}
	if got := deadRefs(t, res); got != "" {
		t.Errorf("hazards %s", got)
	}
	const quoted = "Pages[&apos;It&apos;&apos;s [2]&apos;]!"
	swaps := map[string][]string{
		"/visio/pages/pages.xml": {"Name='Page-2'", "Name='It&apos;s [2]'", "NameU='Page-2'", "NameU='It&apos;s [2]'", "Pages[Page-2]!", quoted},
		"/visio/pages/page1.xml": {"V='Page-2'", "V='It&apos;s [2]'"},
		"/visio/pages/page3.xml": {"Pages[Page-2]!", quoted, `GOTOPAGE("Page-2")`, `GOTOPAGE("It&apos;s [2]")`, "V='Page-2/Sheet.4'", "V='It&apos;s [2]/Sheet.4'"},
		"/visio/document.xml":    {"Pages[PAGE-2]!", quoted},
	}
	before, parts := partsOf(t, src), partsOf(t, out)
	if !bytes.Contains(before["/visio/pages/page3.xml"], []byte("V='Page-2'")) {
		t.Error("the fixture has no hyperlink to a page of another file")
	}
	for name := range changedParts(before, parts) {
		if want := strings.NewReplacer(swaps[name]...).Replace(string(before[name])); want != string(parts[name]) {
			t.Errorf("%s:\n%s\nwant\n%s", name, parts[name], want)
		}
	}
	for name := range swaps {
		if bytes.Equal(before[name], parts[name]) {
			t.Errorf("%s did not change", name)
		}
	}
}

// TestRenamedPageIsFollowedInMasters checks that a master's formula that
// names the page is rewritten too.
func TestRenamedPageIsFollowedInMasters(t *testing.T) {
	src := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/masters/master1.xml": {"F='Width*0.5'", "F='Pages[Page-1]!User.k*Width*0.5'"},
	})
	_, out, err := runPlan(t, src, `{"ops":[{"op":"page.rename","at":"page0","name":"Main"}]}`)
	if err != nil {
		t.Fatal(err)
	}
	holds(t, partsOf(t, out), "/visio/masters/master1.xml", []string{"F='Pages[Main]!User.k*Width*0.5'"}, []string{"Page-1"})
}

// TestRenamedBackWritesNothing checks that a page renamed and renamed
// back leaves every reference as the input has it, byte for byte.
func TestRenamedBackWritesNothing(t *testing.T) {
	src := vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/pages/page3.xml": {`F='GOTOPAGE("Page-2")'`, `F='GOTOPAGE(&#34;Page-2&quot;)'`},
	})
	res, _, err := runPlan(t, src, `{"ops":[{"op":"page.rename","at":"page1","name":"B"},{"op":"page.rename","at":"page1","name":"Page-2"}]}`)
	if err != nil {
		t.Fatal(err)
	}
	if len(res.Parts) != 0 {
		t.Errorf("changed %v", res.Parts)
	}
}

// TestDeadReferences checks that what still names a deleted shape or
// page is reported, and only that, and that the cells keep their
// formulas.
func TestDeadReferences(t *testing.T) {
	const (
		toPage = "page0/s2: Hyperlink.Row_1.SubAddress refers to page1, which the plan deleted\n" +
			"page2/s1: LineWeight, EventDblClick, Hyperlink.Row_1.SubAddress refer to page1, which the plan deleted\n" +
			"page0: PageBottomMargin refers to page1, which the plan deleted"
		reused = "page2/s1: LineWeight, Hyperlink.Row_1.SubAddress refer to page1, which the plan deleted"
	)
	for _, c := range []struct{ name, ops, want string }{
		{"a shape", `{"op":"object.delete","at":"page0/s6"}`,
			"page0/s1: FillForegnd refers to page0/s6, which the plan deleted\n" +
				"page1/s4: User.w.Value refers to page0/s6, which the plan deleted"},
		{"a shape named from another page", `{"op":"object.delete","at":"page1/s4"}`,
			"page2/s1: LineWeight, Hyperlink.Row_1.SubAddress refer to page1/s4, which the plan deleted"},
		{"a shape nothing names", `{"op":"object.delete","at":"page0/s2"}`, ""},
		{"a page", `{"op":"page.delete","at":"page1"}`, toPage},
		{"a page renamed first", `{"op":"page.rename","at":"page1","name":"B"},{"op":"page.delete","at":"page1"}`, toPage},
		{"a page whose name a new one takes", `{"op":"page.delete","at":"page1"},{"op":"page.add","name":"page-2"}`, reused},
		{"a holder deleted too", `{"op":"page.delete","at":"page1"},{"op":"object.delete","at":"page0/s2"},{"op":"object.delete","at":"page2/s1"}`,
			"page0: PageBottomMargin refers to page1, which the plan deleted"},
	} {
		res, out, err := runPlan(t, vsdxtest.Fixture(t, "v20-refs"), `{"ops":[`+c.ops+`]}`)
		if err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		if got := deadRefs(t, res); got != c.want {
			t.Errorf("%s:\n%s\nwant\n%s", c.name, got, c.want)
		}
		if c.name == "a shape" {
			holds(t, partsOf(t, out), "/visio/pages/page1.xml", []string{"F='Sheet.6!FillForegnd'"}, nil)
		}
	}
}

// TestPageWithAssociatedPageStays checks that page.delete refuses a page
// another page names as its associated page, by ID.
func TestPageWithAssociatedPageStays(t *testing.T) {
	src := vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/pages/pages.xml": {"<Page ID='2'", "<Page ID='2' AssociatedPage='1'"},
	})
	_, _, err := runPlan(t, src, `{"ops":[{"op":"page.delete","at":"page1"}]}`)
	if err == nil || !strings.Contains(err.Error(), "page1 is the associated page of page2; delete page2 first") {
		t.Errorf("got %v", err)
	}
}

// TestManyRenamesAreRenamesInTurn checks that a plan of many renames
// writes what a plan for each of them writes: page names that change
// hands, that only a dangling reference had, that hold a "/" or a
// quote, and renames between other operations.
func TestManyRenamesAreRenamesInTurn(t *testing.T) {
	src := vsdxtest.Patched(t, "v20-refs", map[string][2]string{
		"visio/pages/pages.xml": {"Name='Page 3' NameU='Page 3'", "Name='Page 3' NameU='Third'"},
		"visio/pages/page3.xml": {"<Cell N='FlipY' V='0'/><ForeignData", "<Cell N='FlipY' V='0'/>" +
			"<Cell N='LineWeight' V='0' F='Pages[B]!A+Pages[third]!A+Pages[Page 3]!A+Pages[C/D]!A+HYPERLINK(\"\",\"c/d/Sheet.1\")'/><ForeignData"},
	})
	const rename = `{"op":"page.rename","at":"page%d","name":%q}`
	for i, plan := range [][]string{
		{fmt.Sprintf(rename, 1, "T"), fmt.Sprintf(rename, 2, "Page-2"), fmt.Sprintf(rename, 1, "Page 3"), fmt.Sprintf(rename, 2, "Z"), fmt.Sprintf(rename, 1, "Y")},
		{fmt.Sprintf(rename, 0, "B"), fmt.Sprintf(rename, 0, "Q"), fmt.Sprintf(rename, 2, "b"), fmt.Sprintf(rename, 2, "W")},
		{fmt.Sprintf(rename, 1, "C"), fmt.Sprintf(rename, 0, "C/D"), fmt.Sprintf(rename, 1, "E"), fmt.Sprintf(rename, 0, "it's [1]/x"), fmt.Sprintf(rename, 0, "C"), fmt.Sprintf(rename, 0, "last")},
		{fmt.Sprintf(rename, 2, "third"), fmt.Sprintf(rename, 2, "THIRD"), fmt.Sprintf(rename, 2, "Page 3"), fmt.Sprintf(rename, 2, "V")},
		{fmt.Sprintf(rename, 1, "M"), `{"op":"object.duplicate","at":"page0/s2"}`, fmt.Sprintf(rename, 1, "N"), `{"op":"object.delete","at":"page2/s1"}`, fmt.Sprintf(rename, 1, "O")},
	} {
		_, once, err := runPlan(t, src, `{"ops":[`+strings.Join(plan, ",")+`]}`)
		if err != nil {
			t.Fatalf("plan %d: %v", i, err)
		}
		in := src
		for _, op := range plan {
			_, out, err := runPlan(t, in, `{"ops":[`+op+`]}`)
			if err != nil {
				t.Fatalf("plan %d, %s: %v", i, op, err)
			}
			in = out
		}
		want, got := partsOf(t, in), partsOf(t, once)
		for name := range want {
			if !bytes.Equal(want[name], got[name]) {
				t.Errorf("plan %d: %s:\n%s\nwant\n%s", i, name, got[name], want[name])
			}
		}
	}
}
