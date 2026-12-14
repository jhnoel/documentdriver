package ops_test

import (
	"bytes"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// hyperlinkSection is a Hyperlink section of one row, Row_1, whose
// Address cell stores address with the attributes attr (a formula, or
// nothing), as Visio writes the row.
func hyperlinkSection(address, attr string) string {
	return `<Section N='Hyperlink'><Row N='Row_1'><Cell N='Description' V='Docs'/><Cell N='Address' V='` + address + `'` + attr + `/>` +
		`<Cell N='SubAddress' V=''/><Cell N='ExtraInfo' V=''/><Cell N='Frame' V=''/><Cell N='SortKey' V=''/>` +
		`<Cell N='NewWindow' V='0'/><Cell N='Default' V='0'/><Cell N='Invisible' V='0'/></Row></Section>`
}

// linkObject is the part of a read object the hyperlink tests check.
type linkObject struct {
	ID         string            `json:"id"`
	Hyperlinks []json.RawMessage `json:"hyperlinks"`
	Origins    map[string]string `json:"origins"`
	Omitted    []struct {
		Prop   string `json:"prop"`
		Reason string `json:"reason"`
	} `json:"omitted"`
}

// readLinks returns the object id of page0 of the drawing at path as
// read --detail full shows it, with its hyperlinks as JSON text.
func readLinks(t *testing.T, path, id string) (linkObject, string) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	out, err := read.Page(data, "BASE", "page0", read.Options{Detail: "full"})
	if err != nil {
		t.Fatalf("read.Page: %v", err)
	}
	var page struct {
		Objects []linkObject `json:"objects"`
	}
	if err := json.Unmarshal(out, &page); err != nil {
		t.Fatal(err)
	}
	for _, o := range page.Objects {
		if o.ID == id {
			b, err := json.Marshal(o.Hyperlinks)
			if err != nil {
				t.Fatal(err)
			}
			return o, string(b)
		}
	}
	t.Fatalf("%s: no %s", path, id)
	return linkObject{}, ""
}

// linkPlan applies plan to path, writing out, and returns the error.
func linkPlan(t *testing.T, path, out, plan string) error {
	t.Helper()
	_, err := apply.Run(path, parsePlan(t, plan), apply.Options{Out: out})
	return err
}

// TestHyperlinksSetReadBack checks object.set hyperlinks on V1's s1:
// the list reads back as given (default names Row_1, Row_2 by place,
// empty text and false booleans left out), origin local; sending what
// read shows back writes nothing (no output file); [] removes the
// section; and the stored row has every cell in Visio's order.
func TestHyperlinksSetReadBack(t *testing.T) {
	src := vsdxtest.Fixture(t, "v1-minimal")
	dir := t.TempDir()
	one := filepath.Join(dir, "one.vsdx")
	if err := linkPlan(t, src, one, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[
		{"address":"https://example.com/a","description":"A","new_window":true},
		{"sub_address":"Page-2","name":"Jump","invisible":true}]}]}`); err != nil {
		t.Fatal(err)
	}
	o, got := readLinks(t, one, "page0/s1")
	want := `[{"name":"Row_1","address":"https://example.com/a","description":"A","new_window":true},{"name":"Jump","sub_address":"Page-2","invisible":true}]`
	if got != want {
		t.Errorf("hyperlinks = %s, want %s", got, want)
	}
	if o.Origins["hyperlinks"] != "local" {
		t.Errorf("origins.hyperlinks = %q, want local", o.Origins["hyperlinks"])
	}
	parts, err := laws.Parts(one)
	if err != nil {
		t.Fatal(err)
	}
	row := `<Row N='Row_1'><Cell N='Description' V='A'/><Cell N='Address' V='https://example.com/a'/><Cell N='SubAddress' V=''/><Cell N='ExtraInfo' V=''/><Cell N='Frame' V=''/><Cell N='SortKey' V=''/><Cell N='NewWindow' V='1'/><Cell N='Default' V='0'/><Cell N='Invisible' V='0'/></Row>`
	if !bytes.Contains(parts["/visio/pages/page1.xml"], []byte(row)) {
		t.Errorf("page1.xml lacks the stored row %s", row)
	}

	same := filepath.Join(dir, "same.vsdx")
	if err := linkPlan(t, one, same, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":`+got+`}]}`); err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(same); !errors.Is(err, os.ErrNotExist) {
		t.Errorf("writing read's hyperlinks back wrote %s (stat %v)", same, err)
	}

	none := filepath.Join(dir, "none.vsdx")
	if err := linkPlan(t, one, none, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[]}]}`); err != nil {
		t.Fatal(err)
	}
	if _, got := readLinks(t, none, "page0/s1"); got != "null" {
		t.Errorf("after []: hyperlinks = %s, want none", got)
	}
	orig, err := laws.Parts(src)
	if err != nil {
		t.Fatal(err)
	}
	back, err := laws.Parts(none)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(orig["/visio/pages/page1.xml"], back["/visio/pages/page1.xml"]) {
		t.Errorf("set then [] did not give V1's page1.xml back")
	}
}

// TestHyperlinksObjectAdd checks object.add hyperlinks: the new shape
// carries them, and a plan that adds a shape and sets them through
// its alias reads the same.
func TestHyperlinksObjectAdd(t *testing.T) {
	src := vsdxtest.Fixture(t, "v1-minimal")
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if err := linkPlan(t, src, out, `{"ops":[
		{"op":"object.add","at":"page0","geom":"rect","box":[0,0,72,72],"as":"a","hyperlinks":[{"address":"mailto:x@example.com"}]},
		{"op":"object.add","at":"page0","geom":"ellipse","box":[100,0,72,72],"as":"b"},
		{"op":"object.set","at":"$b","hyperlinks":[{"address":"mailto:x@example.com"}]}]}`); err != nil {
		t.Fatal(err)
	}
	want := `[{"name":"Row_1","address":"mailto:x@example.com"}]`
	for _, id := range []string{"page0/s2", "page0/s3"} {
		if _, got := readLinks(t, out, id); got != want {
			t.Errorf("%s hyperlinks = %s, want %s", id, got, want)
		}
	}
}

// TestHyperlinksInheritedFromMaster checks the master rows: V2's
// master2 given a Hyperlink row, its instance s1 reads it with origin
// master; read's list sent back writes nothing; any other list
// (another address, [], an added row) is refused at hyperlinks,
// on object.set and on object.add of the master.
func TestHyperlinksInheritedFromMaster(t *testing.T) {
	src := vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/masters/master1.xml": {"<Section N='Property'>", hyperlinkSection("https://example.com/docs", "") + "<Section N='Property'>"},
	})
	o, got := readLinks(t, src, "page0/s1")
	if want := `[{"name":"Row_1","address":"https://example.com/docs","description":"Docs"}]`; got != want {
		t.Fatalf("s1 hyperlinks = %s, want %s", got, want)
	}
	if o.Origins["hyperlinks"] != "master" {
		t.Errorf("origins.hyperlinks = %q, want master", o.Origins["hyperlinks"])
	}
	same := filepath.Join(t.TempDir(), "same.vsdx")
	if err := linkPlan(t, src, same, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":`+got+`}]}`); err != nil {
		t.Fatalf("identity: %v", err)
	}
	if _, err := os.Stat(same); !errors.Is(err, os.ErrNotExist) {
		t.Errorf("identity on an instance wrote %s", same)
	}
	for _, plan := range []string{
		`{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[{"address":"https://example.com/other"}]}]}`,
		`{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[]}]}`,
		`{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[{"address":"https://example.com/docs","description":"Docs"},{"address":"https://example.com/2"}]}]}`,
		`{"ops":[{"op":"object.add","at":"page0","master":"master2","box":[0,0,72,54],"hyperlinks":[{"address":"https://example.com/other"}]}]}`,
	} {
		expectRefusal(t, src, plan, "hyperlinks", "inherits hyperlinks from master2")
	}
}

// TestHyperlinksFormulaRefused checks the formula rule: a local
// Address bound to a formula is refused, in the formula refusal form
// at hyperlinks, while sending read's list back writes nothing.
func TestHyperlinksFormulaRefused(t *testing.T) {
	src := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {"<Section N='Character'>", hyperlinkSection("https://example.com/x", ` F='User.Link'`) + "<Section N='Character'>"},
	})
	_, got := readLinks(t, src, "page0/s1")
	same := filepath.Join(t.TempDir(), "same.vsdx")
	if err := linkPlan(t, src, same, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":`+got+`}]}`); err != nil {
		t.Fatalf("identity: %v", err)
	}
	if _, err := os.Stat(same); !errors.Is(err, os.ErrNotExist) {
		t.Errorf("identity wrote %s", same)
	}
	expectRefusal(t, src, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[]}]}`, "hyperlinks", "Hyperlink.Row_1.Address is bound to a formula vsdx does not evaluate")
	out := filepath.Join(t.TempDir(), "out.vsdx")
	err := linkPlan(t, src, out, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[]}]}`)
	var ce *cli.Error
	if !errors.As(err, &ce) || ce.Detail != "Hyperlink.Row_1.Address F=User.Link" {
		t.Errorf("detail of %v, want Hyperlink.Row_1.Address F=User.Link", err)
	}
}

// TestHyperlinksBadBoolean checks a stored boolean that is not one:
// read leaves it out with an omission naming the cell, and the row is
// still replaced by a write (it differs from what read shows).
func TestHyperlinksBadBoolean(t *testing.T) {
	src := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {"<Section N='Character'>", strings.Replace(hyperlinkSection("https://example.com/x", ""), "<Cell N='NewWindow' V='0'/>", "<Cell N='NewWindow' V='maybe'/>", 1) + "<Section N='Character'>"},
	})
	o, got := readLinks(t, src, "page0/s1")
	if want := `[{"name":"Row_1","address":"https://example.com/x","description":"Docs"}]`; got != want {
		t.Errorf("hyperlinks = %s, want %s", got, want)
	}
	found := false
	for _, om := range o.Omitted {
		if om.Prop == "hyperlinks[0].NewWindow" && om.Reason == "Hyperlink.Row_1.NewWindow is not a boolean" {
			found = true
		}
	}
	if !found {
		t.Errorf("omitted = %+v, want hyperlinks[0].NewWindow", o.Omitted)
	}
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if err := linkPlan(t, src, out, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":`+got+`}]}`); err != nil {
		t.Fatal(err)
	}
	if o, _ := readLinks(t, out, "page0/s1"); len(o.Omitted) != 0 {
		t.Errorf("after the write: omitted = %+v, want none", o.Omitted)
	}
}

// TestHyperlinksContainerRefused checks that a container's hyperlinks
// are refused at at, as every write to a container is.
func TestHyperlinksContainerRefused(t *testing.T) {
	path := v1Structure(t, "Container", false)
	expectRefusal(t, path, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[{"address":"https://example.com"}]}]}`, "at", "is a container")
}

// TestHyperlinksContainerIdentity checks that read's hyperlinks sent
// back to a container write nothing (a value equal to what read shows
// is no write), while a different list is refused: the corpus pass
// found containers refusing the identity write.
func TestHyperlinksContainerIdentity(t *testing.T) {
	path := v1Structure(t, "Container", false)
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if err := linkPlan(t, path, out, `{"ops":[{"op":"object.set","at":"page0/s1","hyperlinks":[]}]}`); err != nil {
		t.Fatalf("identity on a container: %v", err)
	}
	if _, err := os.Stat(out); !errors.Is(err, os.ErrNotExist) {
		t.Errorf("identity on a container wrote %s", out)
	}
}
