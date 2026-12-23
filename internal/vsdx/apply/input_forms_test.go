package apply

import (
	"bytes"
	"encoding/binary"
	"encoding/json"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"reflect"
	"regexp"
	"slices"
	"strings"
	"testing"
	"unicode/utf16"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// formPlans are plans that write every kind of new element a page and the
// page list take, for the fixture v5-glue.
var formPlans = map[string]string{
	"move":      `{"op":"object.move","at":"page0/s1","dx":36}`,
	"fill":      `{"op":"object.set","at":"page0/s1","fill":{"hex":"#FF0000"}}`,
	"line":      `{"op":"object.set","at":"page0/s1","line":{"w":2,"color":"#00FF00","dash":2}}`,
	"unglue":    `{"op":"object.set","at":"page0/s3","from_glue":"none"}`,
	"glue":      `{"op":"object.set","at":"page0/s5","to_glue":"s2:1"}`,
	"link":      `{"op":"object.set","at":"page0/s1","hyperlinks":[{"address":"https://a.example/"}]}`,
	"text":      `{"op":"text.set","at":"page0/s1","html":"<p>a <b>b</b></p><p>c</p>"}`,
	"prop":      `{"op":"prop.add","at":"page0/s1","name":"Cost","type":"number","value":3}`,
	"layers":    `{"op":"page.set","at":"page0","layers":[{"name":"L"}]}`,
	"size":      `{"op":"page.set","at":"page0","size":[595,842]}`,
	"add":       `{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"html":"<p>n</p>"}`,
	"connector": `{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:1","to_glue":"s2:1"}`,
	"duplicate": `{"op":"object.duplicate","at":"page0/s1","dx":9}`,
	"group":     `{"op":"group.create","at":["page0/s1","page0/s2"]}`,
	"delete":    `{"op":"object.delete","at":"page0/s1"}`,
	"page":      `{"op":"page.add","name":"New"}`,
	"rename":    `{"op":"page.rename","at":"page0","name":"New"}`,
}

// formResult applies plan to the drawing at path and returns the result
// without its paths and hashes, what read shows of the output's page
// page0, and the output's path. It fails when a part the result does not
// name changed.
func formResult(t *testing.T, path, plan string) (result, page, out string) {
	t.Helper()
	p, errs := ops.ParsePlan([]byte(`{"ops":[` + plan + `]}`))
	if len(errs) != 0 {
		t.Fatal(errs)
	}
	out = filepath.Join(t.TempDir(), "out.vsdx")
	res, err := Run(path, p, Options{Out: out})
	if err != nil {
		return err.Error(), "", ""
	}
	b, err := json.Marshal([]any{res.Changed, res.Deleted, res.Aliases, res.Hazards})
	if err != nil {
		t.Fatal(err)
	}
	if len(res.Parts) == 0 {
		return string(b), "", out
	}
	in, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	got, err := laws.Parts(out)
	if err != nil {
		t.Fatal(err)
	}
	for n := range in {
		if !slices.Contains(res.Parts, opc.PartKey(n)) && !bytes.Equal(got[n], in[n]) {
			t.Errorf("%s changed and the result does not name it", n)
		}
	}
	return string(b), readForm(t, out), out
}

// readForm returns what read shows of page0 of the drawing at path.
func readForm(t *testing.T, path string) string {
	t.Helper()
	input, err := os.ReadFile(path) //nolint:gosec // G304: a path of the test's own directory
	if err != nil {
		t.Fatal(err)
	}
	b, err := read.Page(input, "", "page0", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// sameEdits checks that every plan of formPlans does on the drawing at
// path what it does on the fixture v5-glue, that a part the result does
// not name keeps its bytes, and that a plan that changes nothing writes
// nothing.
func sameEdits(t *testing.T, path string) {
	t.Helper()
	plain := vsdxtest.Fixture(t, "v5-glue")
	if got, want := readForm(t, path), readForm(t, plain); got != want {
		t.Errorf("read shows\n%s\nwant\n%s", got, want)
	}
	for name, plan := range formPlans {
		t.Run(name, func(t *testing.T) {
			wantRes, wantPage, _ := formResult(t, plain, plan)
			if wantPage == "" {
				t.Fatalf("the plan fails on the fixture: %s", wantRes)
			}
			res, page, _ := formResult(t, path, plan)
			if res != wantRes {
				t.Errorf("result %s, want %s", res, wantRes)
			}
			if page != wantPage {
				t.Errorf("read after write shows\n%s\nwant\n%s", page, wantPage)
			}
		})
	}
	_, _, out := formResult(t, path, `{"op":"object.move","at":"page0/s1","dx":0}`)
	if _, err := os.Stat(out); !errors.Is(err, fs.ErrNotExist) {
		t.Errorf("a move by nothing wrote the drawing (%v)", err)
	}
}

// renamePart gives the member old the name renamed, with its
// relationships part and wherever types and the relationships in rels
// name it by suffix.
func renamePart(m map[string]string, rels, old, renamed string) {
	relsOf := func(n string) string { return strings.TrimPrefix(opc.RelsName("/"+n), "/") }
	m[renamed] = m[old]
	delete(m, old)
	if r, ok := m[relsOf(old)]; ok {
		m[relsOf(renamed)] = r
		delete(m, relsOf(old))
	}
	base := func(n string) string { return n[strings.LastIndexByte(n, '/')+1:] }
	for _, n := range []string{"[Content_Types].xml", rels} {
		m[n] = strings.ReplaceAll(m[n], base(old)+`"`, base(renamed)+`"`)
	}
}

// TestPageListName checks that the page list is found by its
// relationship: under another name every operation does what it does
// under the usual one.
func TestPageListName(t *testing.T) {
	path := vsdxtest.Rewritten(t, "v5-glue", func(m map[string]string) {
		renamePart(m, "visio/_rels/document.xml.rels", "visio/pages/pages.xml", "visio/pages/list.xml")
	})
	sameEdits(t, path)
}

// TestCustomPartName checks that RecalcDocument goes into the custom
// properties the drawing has, whatever their part is called, and that a
// part that cannot be read is named.
func TestCustomPartName(t *testing.T) {
	const part = "docProps/own.xml"
	with := func(body string) string {
		return vsdxtest.Rewritten(t, "v5-glue", func(m map[string]string) {
			m[part] = body
			m["_rels/.rels"] = strings.Replace(m["_rels/.rels"], "</Relationships>",
				`<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties" Target="`+part+`"/></Relationships>`, 1)
			m["[Content_Types].xml"] = strings.Replace(m["[Content_Types].xml"], "</Types>",
				`<Override PartName="/`+part+`" ContentType="application/vnd.openxmlformats-officedocument.custom-properties+xml"/></Types>`, 1)
		})
	}
	const head = `<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes">`
	_, _, out := formResult(t, with(head+"</Properties>"), formPlans["move"])
	parts, err := laws.Parts(out)
	if err != nil {
		t.Fatal(err)
	}
	if b := string(parts["/"+part]); !strings.Contains(b, `name="RecalcDocument"`) {
		t.Errorf("%s = %s, want RecalcDocument in it", part, b)
	}
	if _, ok := parts["/docProps/custom.xml"]; ok {
		t.Error("a second custom properties part was added")
	}
	res, _, _ := formResult(t, with("<Properties"), formPlans["move"])
	if want := "RecalcDocument not set: " + part + " cannot be read"; !strings.Contains(res, want) {
		t.Errorf("result %s, want %q in it", res, want)
	}
}

// tagName matches the start of a start or end tag with no prefix.
var tagName = regexp.MustCompile(`<(/?)([A-Za-z]+)([\s/>])`)

// prefixed returns the text of a part with the default namespace of its
// root bound to the prefix v, every element named with it, and other as
// the default namespace ("" for none).
func prefixed(body, other string) string {
	body = tagName.ReplaceAllString(body, "<${1}v:$2$3")
	if other != "" {
		other = " xmlns='" + other + "'"
	}
	return strings.Replace(body, " xmlns=", other+" xmlns:v=", 1)
}

// TestPrefixedNames checks that a drawing whose elements are named with a
// prefix takes every edit, and that a new element gets that prefix, also
// where the default namespace is another vocabulary's.
func TestPrefixedNames(t *testing.T) {
	for _, tc := range []struct {
		name, other string
		parts       []string
	}{
		{"page", "", []string{"visio/pages/page1.xml"}},
		{"list", "", []string{"visio/pages/pages.xml"}},
		{"every part", "", []string{"visio/document.xml", "visio/pages/pages.xml", "visio/pages/page1.xml"}},
		{"other default", "urn:other", []string{"visio/pages/pages.xml", "visio/pages/page1.xml"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			path := vsdxtest.Rewritten(t, "v5-glue", func(m map[string]string) {
				for _, n := range tc.parts {
					m[n] = prefixed(m[n], tc.other)
				}
			})
			sameEdits(t, path)
			for name, plan := range formPlans {
				_, _, out := formResult(t, path, plan)
				parts, err := laws.Parts(out)
				if err != nil {
					t.Fatal(err)
				}
				for _, n := range tc.parts {
					if at := tagName.FindIndex(parts["/"+n]); at != nil {
						t.Errorf("%s: %s has an element with no prefix: %.80s", name, n, parts["/"+n][at[0]:])
					}
				}
			}
		})
	}
}

// TestPrefixedCustomProperties checks that RecalcDocument goes into a
// custom properties part under the prefix the part uses.
func TestPrefixedCustomProperties(t *testing.T) {
	path := vsdxtest.Rewritten(t, "v5-glue", func(m map[string]string) {
		m["docProps/custom.xml"] = `<p:Properties xmlns:p="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties"></p:Properties>`
	})
	_, _, out := formResult(t, path, formPlans["move"])
	parts, err := laws.Parts(out)
	if err != nil {
		t.Fatal(err)
	}
	b := string(parts["/docProps/custom.xml"])
	if !strings.Contains(b, "<p:property ") || !strings.Contains(b, "</p:property></p:Properties>") {
		t.Errorf("custom.xml = %s, want a p:property", b)
	}
}

// sameFind checks that find shows on the fixture v2-master with every
// member rewritten by form what it shows on the fixture.
func sameFind(t *testing.T, form func(string) string) {
	t.Helper()
	find := func(path string) *read.FindResult {
		input, err := os.ReadFile(path) //nolint:gosec // G304: a path of the test's own directory
		if err != nil {
			t.Fatal(err)
		}
		res, err := read.Find(input, "", read.FindRequest{Query: "e"})
		if err != nil {
			t.Fatal(err)
		}
		return res
	}
	want := find(vsdxtest.Fixture(t, "v2-master"))
	if len(want.Matches) == 0 {
		t.Fatal("no matches in the fixture")
	}
	if got := find(everyMember(t, "v2-master", form)); !reflect.DeepEqual(got, want) {
		t.Errorf("find shows %+v, want %+v", got, want)
	}
}

// everyMember returns the path of the fixture name with every member
// rewritten by form.
func everyMember(t *testing.T, name string, form func(string) string) string {
	t.Helper()
	return vsdxtest.Rewritten(t, name, func(m map[string]string) {
		for n := range m {
			m[n] = form(m[n])
		}
	})
}

// TestByteOrderMark checks that a drawing whose parts start with a UTF-8
// byte order mark is searched and edited like one without.
func TestByteOrderMark(t *testing.T) {
	form := func(b string) string { return "\uFEFF" + strings.TrimPrefix(b, "\uFEFF") }
	sameFind(t, form)
	sameEdits(t, everyMember(t, "v5-glue", form))
}

// TestUTF16 checks that a drawing whose parts are stored in UTF-16, of
// either byte order, is read, searched and edited like one in UTF-8, and
// that an edit writes the parts it changes in UTF-8 (sameEdits holds the
// others to their bytes).
func TestUTF16(t *testing.T) {
	for name, order := range map[string]binary.AppendByteOrder{"little endian": binary.LittleEndian, "big endian": binary.BigEndian} {
		t.Run(name, func(t *testing.T) {
			form := func(b string) string {
				text := strings.Replace(strings.TrimPrefix(b, "\uFEFF"), `encoding="UTF-8"`, `encoding="UTF-16"`, 1)
				out := order.AppendUint16(nil, 0xFEFF)
				for _, u := range utf16.Encode([]rune(text)) {
					out = order.AppendUint16(out, u)
				}
				return string(out)
			}
			sameFind(t, form)
			path := everyMember(t, "v5-glue", form)
			sameEdits(t, path)
			_, _, out := formResult(t, path, formPlans["move"])
			parts, err := laws.Parts(out)
			if err != nil {
				t.Fatal(err)
			}
			if b := string(parts["/visio/pages/page1.xml"]); !strings.HasPrefix(b, "<") || strings.Contains(b, "UTF-16") {
				t.Errorf("the edited page starts with %q, want UTF-8 that says so", b[:min(len(b), 60)])
			}
		})
	}
}
