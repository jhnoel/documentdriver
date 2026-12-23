package cli

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"io"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// Hash is the base of a document: "sha256:" and the hex SHA-256 of its
// bytes.
func Hash(data []byte) string {
	s := sha256.Sum256(data)
	return "sha256:" + hex.EncodeToString(s[:])
}

// WriteJSON writes one JSON document and a newline. b is the format's
// compact layout; pretty re-indents it.
func WriteJSON(w io.Writer, b []byte, pretty bool) error {
	b = bytes.TrimRight(b, "\n")
	if pretty {
		var out bytes.Buffer
		if err := json.Indent(&out, b, "", "  "); err != nil {
			return err
		}
		b = out.Bytes()
	}
	if _, err := w.Write(append(b, '\n')); err != nil {
		return Errorf(CodeIO, "", "write the result: %v", err)
	}
	return nil
}

// Result returns the writer a command writes its JSON result to: it
// adds "format", the format the command ran as, as the object's first
// key, in the layout --pretty asks for, and passes the rest on as it
// comes. A result always has keys of its own (base).
func (p *Parsed) Result(w io.Writer) io.Writer {
	open := `{"format":"` + p.format + `",`
	if p.Has("pretty") {
		open = "{\n  \"format\": \"" + p.format + "\","
	}
	return &resultWriter{w: w, open: open}
}

// WriteResult writes b, a command's JSON result, as WriteJSON does, with
// its format first (Result).
func (p *Parsed) WriteResult(w io.Writer, b []byte) error {
	return WriteJSON(p.Result(w), b, p.Has("pretty"))
}

// resultWriter replaces the opening brace of the JSON object written
// through it with open.
type resultWriter struct {
	w    io.Writer
	open string
	done bool
}

// Write passes b on, the first brace replaced.
func (r *resultWriter) Write(b []byte) (int, error) {
	if r.done || len(b) == 0 {
		return r.w.Write(b)
	}
	if b[0] != '{' {
		return 0, Errorf(CodeInternal, "", "the result is not a JSON object")
	}
	r.done = true
	if _, err := io.WriteString(r.w, r.open); err != nil {
		return 0, err
	}
	n, err := r.w.Write(b[1:])
	return n + 1, err
}

// Marshal is the JSON of v without HTML escaping, for results built from
// Go values.
func Marshal(v any) ([]byte, error) { return marshal(v) }

// XML returns the XML of a result as --pretty asks: indented, or with its
// very bytes. XML in another encoding than UTF-8 keeps them too.
func (p *Parsed) XML(b []byte) []byte {
	if !p.Has("pretty") || !utf8.Valid(b) {
		return b
	}
	return []byte(xmlscan.Indent(string(b)))
}
