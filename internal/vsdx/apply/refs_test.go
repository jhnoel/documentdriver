package apply

import (
	"bytes"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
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
