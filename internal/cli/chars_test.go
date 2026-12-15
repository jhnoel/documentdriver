package cli

import "testing"

// TestCharFault: the message names the field, the character as U+XXXX
// and its byte offset; invalid UTF-8 is named as such; storable text
// (tab, line feed, carriage return, astral planes) has no fault.
func TestCharFault(t *testing.T) {
	for _, c := range []struct{ s, want string }{
		{"a\tb\r\n\U0001F600", ""},
		{"ab\x0bc", "name holds the character U+000B at byte 2, which a document cannot store (XML has no such character)"},
		{"é\uFFFE", "name holds the character U+FFFE at byte 2, which a document cannot store (XML has no such character)"},
		{"a\xff", "name is not valid UTF-8 at byte 1"},
	} {
		if got := CharFault("name", c.s); got != c.want {
			t.Errorf("CharFault(%q) = %q, want %q", c.s, got, c.want)
		}
	}
}

// TestXMLTextPaths: every refused string is reported at its own path,
// inside lists and objects, and other kinds are left alone.
func TestXMLTextPaths(t *testing.T) {
	text := []byte(`{"cells":[["a","\u0001"],["\u0002"]],"rule":{"f":["=1","\u000c"]},"n":1}`)
	v, err := ParseJSON(text)
	if err != nil {
		t.Fatal(err)
	}
	d := NewDecoder(text)
	if d.XMLText(v, "ops[0]", "x") {
		t.Fatal("XMLText found nothing")
	}
	var got []string
	for _, e := range d.Errs() {
		if e.Code != CodeInvalidOperation {
			t.Errorf("%s: code %s", e.Path, e.Code)
		}
		got = append(got, e.Path)
	}
	want := []string{"ops[0].cells[0][1]", "ops[0].cells[1][0]", "ops[0].rule.f[1]"}
	if len(got) != len(want) {
		t.Fatalf("paths %v, want %v", got, want)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Errorf("paths %v, want %v", got, want)
			break
		}
	}
}
