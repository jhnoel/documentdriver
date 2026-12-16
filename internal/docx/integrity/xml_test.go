package integrity

import (
	"fmt"
	"strconv"
	"strings"
	"testing"
	"unicode/utf16"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// unescapeCase decodes the escapes of a wellFormedness input.
func unescapeCase(t *testing.T, s string) []byte {
	t.Helper()
	var out []byte
	for i := 0; i < len(s); i++ {
		if s[i] == '\\' && i+1 < len(s) {
			switch s[i+1] {
			case 'n':
				out, i = append(out, '\n'), i+1
				continue
			case 'r':
				out, i = append(out, '\r'), i+1
				continue
			case 't':
				out, i = append(out, '\t'), i+1
				continue
			case 'x':
				b, err := strconv.ParseUint(s[i+2:i+4], 16, 8)
				if err != nil {
					t.Fatal(err)
				}
				out, i = append(out, byte(b)), i+3
				continue
			}
		}
		out = append(out, s[i])
	}
	return out
}

// Ported from the tests of docxdriver 0.5.2's integrity/tree.rs.

func TestRejectsWhatWordRejects(t *testing.T) {
	for _, c := range []struct{ in, want string }{
		{"<a/>", ""},
		{"<!DOCTYPE a><a/>", "DTD"},
		{"<a>&#1;</a>", "U+0001"},
		{"<a>\x01</a>", "U+0001"},
		{"<p:a/>", "undeclared"},
		{"<a b='1' b='2'/>", "not well-formed"},
		{"<a xmlns:x='u' xmlns:y='u' x:b='1' y:b='2'/>", "not well-formed"},
		{"<a><b></a>", "not well-formed"},
		{"<a/><b/>", "not well-formed"},
		{"<a>&nbsp;</a>", "not well-formed"},
		{"<?xml version='1.0' encoding='windows-1252'?><a/>", "windows-1252"},
	} {
		_, got := parseXML([]byte(c.in))
		if c.want == "" && got != "" || !strings.Contains(got, c.want) {
			t.Errorf("%q: %q, want it to contain %q", c.in, got, c.want)
		}
	}
	utf16 := []byte{0xFF, 0xFE}
	for _, u := range utf16Units("<?xml version='1.0' encoding='UTF-8'?><a/>") {
		utf16 = append(utf16, byte(u), byte(u>>8))
	}
	if _, got := parseXML(utf16); !strings.Contains(got, "is utf-16") {
		t.Errorf("UTF-16 declared UTF-8: %q", got)
	}
}

func utf16Units(s string) []uint16 { return utf16.Encode([]rune(s)) }

func mustParse(t *testing.T, s string) *document {
	t.Helper()
	d, msg := parseXML([]byte(s))
	if msg != "" {
		t.Fatalf("%s: %s", s, msg)
	}
	return d
}

// TestDecodedContent checks what the resolved view holds: references
// decoded, line ends normalised in text and attribute values, CDATA merged
// into text.
func TestDecodedContent(t *testing.T) {
	d := mustParse(t, "<a b='x\r\ny&#10;z'>1&lt;\r\n2<![CDATA[<3\r]]>&#13;</a>")
	if got := d.root.attrOr("", "b"); got != "x y\nz" {
		t.Errorf("attribute %q", got)
	}
	if got := d.root.text(); got != "1<\n2<3\n\r" {
		t.Errorf("text %q", got)
	}
	if !d.root.hasText() {
		t.Error("the root has no text of its own")
	}
}

// dumpView writes a view in document order: names, attributes,
// declarations, text runs and element offsets.
func dumpView(d *document) string {
	var b strings.Builder
	for e := range d.elements() {
		fmt.Fprintf(&b, "%d %q %q %q parent=%d first=%d next=%d end=%d", e.index, e.ns, e.local, e.prefix, e.parent, e.first, e.next, e.end)
		for _, a := range e.attrs() {
			fmt.Fprintf(&b, " @%q:%q:%q=%q", a.ns, a.prefix, a.local, a.value)
		}
		if e.decls {
			fmt.Fprintf(&b, " decls=%q", d.decls[e.index])
		}
		fmt.Fprintf(&b, " text=%q own=%v", e.text(), e.hasText())
		if d.starts != nil {
			fmt.Fprintf(&b, " start=%d", d.starts[e.index])
		}
		b.WriteByte('\n')
	}
	return b.String()
}

// TestScanViewMatchesTree checks that the view built as a part is read
// (tree.Scan) is the one built from its parsed tree.
func TestScanViewMatchesTree(t *testing.T) {
	for _, in := range []string{
		"<a b='x\r\ny&#10;z'>1&lt;\r\n2<![CDATA[<3\r]]>&#13;</a>",
		`<?xml version="1.0"?><!--c--><w:document xmlns:w="urn:w" xmlns="urn:d"><w:body><w:p w:x="1"> a <!--k--> b <w:r><?pi x?><w:t xml:space="preserve"> t </w:t></w:r> tail</w:p><x xmlns=""/><y/></w:body></w:document><!--after-->`,
		`<r xmlns:a="urn:a"><a:x a:y="1" z="2"><b xmlns:a="urn:b" a:q="3"/></a:x></r>`,
	} {
		d, err := tree.Parse([]byte(in))
		if err != nil {
			t.Fatal(err)
		}
		want, msg := build(d)
		if msg != "" {
			t.Fatalf("%s: %s", in, msg)
		}
		got := mustParse(t, in)
		if a, b := dumpView(got), dumpView(want); a != b {
			t.Errorf("%s: scanned view\n%s\nwant\n%s", in, a, b)
		}
	}
}

// TestIsNCNameRefusesAColon checks that isNCName, over the shared
// xmlscan name tables, admits an NCName and refuses a colon at its
// start, middle, or end (a colon names a QName, never an NCName).
func TestIsNCNameRefusesAColon(t *testing.T) {
	for _, s := range []string{"a", "_a-1.0", "éx"} {
		if !isNCName(s) {
			t.Errorf("isNCName(%q) = false, want true", s)
		}
	}
	for _, s := range []string{":", ":a", "a:", "a:b", "a:b:c"} {
		if isNCName(s) {
			t.Errorf("isNCName(%q) = true, want false", s)
		}
	}
}

// parseXML is parsePart of a part's bytes.
func parseXML(b []byte) (*document, string) { return parsePart(string(b)) }

// parseXMLTree is parsePartTree of a part's bytes.
func parseXMLTree(b []byte) (*document, string) { return parsePartTree(string(b)) }
