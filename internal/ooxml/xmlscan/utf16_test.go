package xmlscan_test

import (
	"encoding/binary"
	"strings"
	"testing"
	"unicode/utf16"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// inUTF16 returns s in UTF-16 with its byte order mark.
func inUTF16(s string, order binary.AppendByteOrder) string {
	b := order.AppendUint16(nil, 0xFEFF)
	for _, u := range utf16.Encode([]rune(s)) {
		b = order.AppendUint16(b, u)
	}
	return string(b)
}

// TestDecodeUTF16 checks both byte orders, and that text without the mark
// or not well formed is not decoded.
func TestDecodeUTF16(t *testing.T) {
	for _, s := range []string{"", "a", "<a>hé €\U0001F600\uFFFD</a>\r\n"} {
		for _, order := range []binary.AppendByteOrder{binary.LittleEndian, binary.BigEndian} {
			src := inUTF16(s, order)
			got, ok := xmlscan.DecodeUTF16(src)
			n, sized := xmlscan.UTF16Size(src)
			if got != s || !ok || n != len(s) || !sized {
				t.Errorf("%v: DecodeUTF16 = %q, %v, UTF16Size = %d, %v, want %q", order, got, ok, n, sized, s)
			}
		}
	}
	for _, src := range []string{
		"", "\xFF", "a\x00", "<a/>", "\uFEFF<a/>", "\xFF\xFEa", "\xFE\xFF\x00a\x00",
		"\xFF\xFE\x00\xD8", "\xFF\xFE\x00\xDC", "\xFF\xFE\x00\xDC\x00\xD8", "\xFE\xFF\xD8\x00\x00a",
	} {
		if got, ok := xmlscan.DecodeUTF16(src); ok {
			t.Errorf("DecodeUTF16(%q) = %q, want it refused", src, got)
		}
	}
}

// TestDeclareUTF8 checks which declarations are rewritten, and that only
// the encoding's name changes.
func TestDeclareUTF8(t *testing.T) {
	for _, tc := range []struct{ src, want string }{
		{`<?xml version="1.0" encoding="UTF-16"?><a/>`, `<?xml version="1.0" encoding="UTF-8"?><a/>`},
		{"<?xml version='1.0' encoding = 'utf-16le' standalone='yes'?><a/>", "<?xml version='1.0' encoding = 'UTF-8' standalone='yes'?><a/>"},
		{`<?xml version="1.0"?><a encoding="UTF-16"/>`, `<?xml version="1.0"?><a encoding="UTF-16"/>`},
		{`<a encoding="UTF-16"/>`, `<a encoding="UTF-16"/>`},
		{`<?xml encoding`, `<?xml encoding`},
		{`<?xml encoding?>`, `<?xml encoding?>`},
		{`<?xml encoding=é?>`, `<?xml encoding=é?>`},
		{`<?xml encoding="UTF-16?>`, `<?xml encoding="UTF-16?>`},
	} {
		if got := xmlscan.DeclareUTF8(tc.src); got != tc.want {
			t.Errorf("DeclareUTF8(%q) = %q, want %q", tc.src, got, tc.want)
		}
	}
}

// FuzzDecodeUTF16 checks that any bytes are decoded or refused without a
// panic, that decoded text is valid UTF-8 of the size given before and
// encodes to the same bytes, and that a declaration rewritten once stays.
func FuzzDecodeUTF16(f *testing.F) {
	for _, s := range []string{"", `<?xml version="1.0" encoding="UTF-16"?><a>é\U0001F600</a>`} {
		f.Add(inUTF16(s, binary.LittleEndian))
		f.Add(inUTF16(s, binary.BigEndian))
	}
	f.Fuzz(func(t *testing.T, src string) {
		text, ok := xmlscan.DecodeUTF16(src)
		n, sized := xmlscan.UTF16Size(src)
		if ok != sized || ok && (n != len(text) || 2*n > 3*len(src)) {
			t.Fatalf("DecodeUTF16(%q) = %d bytes, %v; UTF16Size = %d, %v", src, len(text), ok, n, sized)
		}
		if !ok {
			return
		}
		order := binary.AppendByteOrder(binary.LittleEndian)
		if src[0] == 0xFE {
			order = binary.BigEndian
		}
		if !utf8.ValidString(text) || inUTF16(text, order) != src {
			t.Fatalf("DecodeUTF16(%q) = %q, which encodes to other bytes", src, text)
		}
		declared := xmlscan.DeclareUTF8(text)
		if again := xmlscan.DeclareUTF8(declared); again != declared || !strings.HasPrefix(text, "<?xml") && declared != text {
			t.Fatalf("DeclareUTF8(%q) = %q, then %q", text, declared, again)
		}
	})
}
