package opc

import (
	"errors"
	"strings"
	"testing"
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
