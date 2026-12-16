package opc

import (
	"archive/zip"
	"errors"
	"io"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestOpenErrorExplain: a file that is not a zip package is an
// OpenError whose Explain names an OLE compound file when it is one,
// without the package prefix or the name; Error keeps the Go form. A
// limit tripping is a LimitError that still matches ErrLimit.
func TestOpenErrorExplain(t *testing.T) {
	compound := append([]byte{0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1}, make([]byte, 504)...)
	for _, c := range []struct {
		data []byte
		want string
	}{{compound, "OLE compound file"}, {[]byte("short"), "not a zip package"}, {nil, "not a zip package"}} {
		_, err := OpenBytes(c.data, Limits{})
		oe, ok := errors.AsType[*OpenError](err)
		if !ok || !strings.Contains(oe.Explain(), c.want) || strings.Contains(oe.Explain(), "opc:") || !strings.HasPrefix(err.Error(), "opc: (in memory): ") {
			t.Errorf("want %s: %v", c.want, err)
		}
	}
	err := error(limitf("%d zip entries (limit %d)", 3, 2))
	le, ok := errors.AsType[*LimitError](err)
	if !errors.Is(err, ErrLimit) || !ok || le.Explain() != "the package exceeds a safety limit: 3 zip entries (limit 2)" {
		t.Errorf("limit: %v", err)
	}
}

// TestPartErrorExplain: a part that is not well formed, or whose
// reading trips a limit, is a PartError whose Explain names the part
// as read shows it and says what is wrong without the package prefix,
// the tokenizer's form or a byte offset; Error keeps the Go form and
// errors.Is still finds ErrLimit.
func TestPartErrorExplain(t *testing.T) {
	data, err := BuildZip(
		ZipMember{Name: "[Content_Types].xml", Body: `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>`},
		ZipMember{Name: "a.xml", Body: "<a>\n<b>&bad;</b></a>"},
		ZipMember{Name: "big.xml", Body: "<a>" + strings.Repeat(" ", 100) + "</a>"},
	)
	if err != nil {
		t.Fatal(err)
	}
	p, err := OpenBytes(data, Limits{MaxPartSize: 90})
	if err != nil {
		t.Fatal(err)
	}
	for _, c := range []struct {
		part, want string
		limit      bool
	}{
		{"/a.xml", "a.xml is not well-formed XML (line 2: invalid or undefined reference)", false},
		{"/big.xml", "big.xml cannot be read: the package exceeds a safety limit: ", true},
	} {
		pt, err := p.Part(c.part)
		if err != nil {
			t.Fatal(err)
		}
		_, err = pt.Tree()
		pe, ok := errors.AsType[*PartError](err)
		if !ok || !strings.HasPrefix(pe.Explain(), c.want) || !strings.HasPrefix(err.Error(), "opc: "+c.part+": ") {
			t.Errorf("%s: %v", c.part, err)
			continue
		}
		if strings.Contains(pe.Explain(), "offset") || strings.Contains(pe.Explain(), "opc:") || errors.Is(err, ErrLimit) != c.limit {
			t.Errorf("%s: Explain %q (limit %v)", c.part, pe.Explain(), errors.Is(err, ErrLimit))
		}
	}
}

// TestDamagedMemberExplain: a member whose data cannot be decompressed
// (a wrong CRC, corrupt or truncated deflate data) or whose XML is not
// well formed is a PartError naming the part, saying which, without
// the zip reader's or the tokenizer's words.
func TestDamagedMemberExplain(t *testing.T) {
	path, damaged := defectsZip(t)
	p := open(t, path)
	for _, name := range damaged {
		pt, err := p.Part(name)
		if err != nil {
			t.Fatal(err)
		}
		_, err = pt.Tree()
		pe, ok := errors.AsType[*PartError](err)
		want := name[1:] + " cannot be read: its zip member is damaged"
		if name == "/customXml/item1.xml" {
			want = name[1:] + " is not well-formed XML (line 1: "
		}
		if !ok || !strings.HasPrefix(pe.Explain(), want) {
			t.Errorf("%s: %v, want %q", name, err, want)
		}
	}
}

// TestOpenErrorCauses: an open failure that is neither a compound file
// nor a zip format error is worded by its cause, still without a
// prefix or the name (rule A8).
func TestOpenErrorCauses(t *testing.T) {
	for _, c := range []struct {
		err  error
		want string
	}{
		{zip.ErrFormat, "the file is not a zip package"},
		{zip.ErrAlgorithm, "the package uses a zip compression method other than stored or deflated"},
		{io.ErrUnexpectedEOF, "the file cannot be opened as a zip package"},
	} {
		if got := (&OpenError{Name: "deck.pptx", Err: c.err}).Explain(); got != c.want {
			t.Errorf("%v: %q, want %q", c.err, got, c.want)
		}
	}
}

// TestMainPartExplain: each way a main part is unusable (no
// relationship, a missing part, a part that is not well formed, another
// root) is a MainPartError whose Explain is the one wording rule R7
// gives, naming the part without its leading slash.
func TestMainPartExplain(t *testing.T) {
	data, err := BuildZip(
		ZipMember{Name: "[Content_Types].xml", Body: `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>`},
		ZipMember{Name: "w/bad.xml", Body: "<a"},
		ZipMember{Name: "w/other.xml", Body: "<x/>"},
		ZipMember{Name: "w/good.xml", Body: "<document/>"},
	)
	if err != nil {
		t.Fatal(err)
	}
	p, err := OpenBytes(data, Limits{})
	if err != nil {
		t.Fatal(err)
	}
	isDoc := func(n *tree.Node) bool { return n.Local() == "document" }
	for _, c := range []struct{ name, want string }{
		{"", "the package has no document part"},
		{"/w/missing.xml", "the package has no document part: its relationship names w/missing.xml, which is not in the package"},
		{"/w/bad.xml", "w/bad.xml is not well-formed XML (line 1: "},
		{"/w/other.xml", "w/other.xml has no document root"},
	} {
		_, err := p.MainTree(c.name, "document", "document", isDoc)
		me, ok := errors.AsType[*MainPartError](err)
		if !ok || !strings.HasPrefix(me.Explain(), c.want) || strings.Contains(me.Explain(), "opc:") {
			t.Errorf("%q: %v, want %q", c.name, err, c.want)
		}
	}
	if doc, err := p.MainTree("/w/good.xml", "document", "document", isDoc); err != nil || doc.Root().Local() != "document" {
		t.Errorf("good: %v", err)
	}
}
