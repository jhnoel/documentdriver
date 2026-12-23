// Command difffuzz is the Go side of the differential fuzz harness: it
// answers requests on standard input with what the Go engine makes of
// them, so that crates/difffuzz can compare the Rust port with it.
//
// A request is a target name's length (one byte), the name, the input's
// length (four bytes, little endian) and the input; a response is a length
// and the outcome. An outcome is the result as text or bytes, or
// "error: " and the message, or "panic: " and the value.
package main

import (
	"bufio"
	"bytes"
	"compress/flate"
	_ "embed"
	"encoding/binary"
	"fmt"
	"hash/fnv"
	"image"
	_ "image/gif"  // registers the decoder
	_ "image/jpeg" // registers the decoder
	_ "image/png"  // registers the decoder
	"io"
	"os"
	"strings"

	"github.com/jhnoel/documentdriver/internal/htmlx"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// maxOutput bounds what one input may decompress or decode to.
const maxOutput = 4 << 20

// targets are the entry points under comparison, by name.
var targets = map[string]func(b []byte, w *bytes.Buffer) error{
	"xml":      runXML,
	"scan":     runScan,
	"lex":      runLex,
	"codec":    runCodec,
	"zip":      runZip,
	"inflate":  runInflate,
	"deflate":  runDeflate,
	"image":    runImage,
	"html":     func(b []byte, w *bytes.Buffer) error { return runHTML(b, w, false, false) },
	"strict":   func(b []byte, w *bytes.Buffer) error { return runHTML(b, w, false, true) },
	"htmldoc":  func(b []byte, w *bytes.Buffer) error { return runHTML(b, w, true, false) },
	"xlsxfind": runXlsxFind,
	"utf16":    runUTF16,
}

// workbook is the workbook runXlsxFind puts its rows in: a line "== name"
// before each part.
//
//go:embed workbook.txt
var workbook string

// runXlsxFind searches a workbook of one sheet. The input is a line of flags
// ("i" ignores case, "f" searches formulas), a line with the query, and the
// content of sheetData.
func runXlsxFind(b []byte, w *bytes.Buffer) error {
	flags, rest, _ := strings.Cut(string(b), "\n")
	query, rows, _ := strings.Cut(rest, "\n")
	var members []opc.ZipMember
	for _, part := range strings.Split(workbook, "\n== ") {
		if name, body, ok := strings.Cut(part, "\n"); ok {
			members = append(members, opc.ZipMember{Name: name, Body: strings.ReplaceAll(body, "ROWS", rows)})
		}
	}
	zip, err := opc.BuildZip(members...)
	if err != nil {
		return err
	}
	req := read.FindRequest{Query: query, IgnoreCase: strings.Contains(flags, "i"), View: model.ViewValues}
	if strings.Contains(flags, "f") {
		req.View = model.ViewFormulas
	}
	res, err := read.Find(zip, req, read.Options{})
	if err != nil {
		return err
	}
	for _, m := range res.Matches {
		fmt.Fprintf(w, "%s %s\n", m.Cell, m.Value)
	}
	for _, n := range res.Notes {
		fmt.Fprintf(w, "note %s: %s\n", n.At, n.Reason)
	}
	return nil
}

// main serves requests until standard input ends.
func main() {
	if err := serve(os.Stdin, os.Stdout); err != nil {
		fmt.Fprintln(os.Stderr, "difffuzz:", err)
		os.Exit(1)
	}
}

// serve answers the requests of r on w.
func serve(r io.Reader, w io.Writer) error {
	in, out := bufio.NewReader(r), bufio.NewWriter(w)
	for {
		n, err := in.ReadByte()
		if err == io.EOF {
			return nil
		}
		if err != nil {
			return fmt.Errorf("reading a request: %w", err)
		}
		name := make([]byte, n)
		if _, err := io.ReadFull(in, name); err != nil {
			return fmt.Errorf("reading a target: %w", err)
		}
		var size uint32
		if err := binary.Read(in, binary.LittleEndian, &size); err != nil {
			return fmt.Errorf("reading a length: %w", err)
		}
		b := make([]byte, size)
		if _, err := io.ReadFull(in, b); err != nil {
			return fmt.Errorf("reading an input: %w", err)
		}
		o := outcome(string(name), b)
		if err := binary.Write(out, binary.LittleEndian, uint32(len(o))); err != nil {
			return fmt.Errorf("writing a length: %w", err)
		}
		if _, err := out.Write(o); err != nil {
			return fmt.Errorf("writing an outcome: %w", err)
		}
		if err := out.Flush(); err != nil {
			return fmt.Errorf("writing an outcome: %w", err)
		}
	}
}

// outcome runs one target on b and renders what came of it.
func outcome(name string, b []byte) (o []byte) {
	var w bytes.Buffer
	defer func() {
		if p := recover(); p != nil {
			o = fmt.Appendf(nil, "panic: %v", p)
		}
	}()
	run, ok := targets[name]
	if !ok {
		return []byte("error: no target " + name)
	}
	if err := run(b, &w); err != nil {
		fmt.Fprintf(&w, "error: %v", err)
	}
	return w.Bytes()
}

// runXML parses b, writes its nodes with names, namespaces, attributes,
// spans and text, then edits every seventh element and writes the bytes.
func runXML(b []byte, w *bytes.Buffer) error {
	doc, err := tree.Parse(b)
	if (err == nil) != (tree.Check(b) == nil) {
		w.WriteString("Parse and Check disagree\n")
	}
	if err != nil {
		return err
	}
	var elements []*tree.Node
	doc.Node().Walk(func(n *tree.Node) bool {
		dumpNode(w, n)
		if n.Kind() == tree.ElementNode {
			fmt.Fprintf(w, " ns=%s children=%d", n.Space(), len(n.Children()))
			elements = append(elements, n)
		}
		w.WriteByte('\n')
		return true
	})
	if !bytes.Equal(doc.Bytes(), b) {
		w.WriteString("the untouched tree writes other bytes\n")
	}
	for i := 0; i < len(elements); i += 7 {
		n := elements[i]
		if err := n.SetAttr("fuzz", "<\"&'\n>"); err != nil {
			fmt.Fprintf(w, "set attr: %v\n", err)
		}
		if err := n.SetText("a<b&c]]>"); i%2 == 1 && err != nil {
			fmt.Fprintf(w, "set text: %v\n", err)
		}
	}
	w.Write(doc.Bytes())
	return nil
}

// dumpNode writes one node's kind, span, name, attributes and text.
func dumpNode(w *bytes.Buffer, n *tree.Node) {
	start, end, _ := n.Span()
	fmt.Fprintf(w, "%s %d %d", n.Kind(), start, end)
	if n.Kind() == tree.ElementNode {
		fmt.Fprintf(w, " %s", n.Name())
		for name, value := range n.AttrsSeq() {
			fmt.Fprintf(w, " %s=%s", name, value)
		}
		return
	}
	fmt.Fprintf(w, " %s", n.Data())
}

// scanner writes what tree.Scan reports.
type scanner struct{ w *bytes.Buffer }

// Start writes a start tag.
func (s scanner) Start(n *tree.Node) error { return s.line("start ", n) }

// End writes an end tag.
func (s scanner) End(n *tree.Node) error { return s.line("end ", n) }

// Leaf writes any other node.
func (s scanner) Leaf(n *tree.Node) error { return s.line("leaf ", n) }

// line writes one event of the scan.
func (s scanner) line(event string, n *tree.Node) error {
	s.w.WriteString(event)
	dumpNode(s.w, n)
	s.w.WriteByte('\n')
	return nil
}

// runScan streams b through tree.Scan.
func runScan(b []byte, w *bytes.Buffer) error { return tree.Scan(b, scanner{w}) }

// runLex walks b with xmlscan.Next, with each tag's attributes and end.
func runLex(b []byte, w *bytes.Buffer) error {
	src := string(b)
	for i := 0; i < len(src); {
		t, err := xmlscan.Next(src, i)
		if err != nil {
			return err
		}
		fmt.Fprintf(w, "%s %d %d %s", t.Kind, t.Start, t.End, t.Name(src))
		if t.IsElement() {
			for a := range xmlscan.Attrs(src, t) {
				fmt.Fprintf(w, " %s=%s", a.Name(src), a.Value(src))
			}
			if t.Start < 256 { // each is a walk to the end of the element
				contentEnd, end, err := xmlscan.ElementEnd(src, t)
				fmt.Fprintf(w, " ends %d %d %v", contentEnd, end, err != nil)
			}
		}
		w.WriteByte('\n')
		i = t.End
	}
	return nil
}

// runCodec decodes and escapes b and checks its characters.
func runCodec(b []byte, w *bytes.Buffer) error {
	s := string(b)
	for _, v := range []string{
		xmlscan.DecodeText(s), xmlscan.DecodeAttr(s), xmlscan.EscapeText(s),
		xmlscan.EscapeAttr(s, '"'), xmlscan.EscapeAttr(s, '\''), xmlscan.EscapeAttrMinimal(s, '"'),
		fmt.Sprint(xmlscan.InvalidCharAt(s), xmlscan.ValidName(s), xmlscan.ValidQName(s)),
	} {
		w.WriteString(v)
		w.WriteByte('\n')
	}
	return nil
}

// runUTF16 decodes b, with a byte order mark put before it when it has
// none, and parses the text.
func runUTF16(b []byte, w *bytes.Buffer) error {
	s := string(b)
	if !xmlscan.IsUTF16(s) {
		s = "\xFF\xFE" + s
	}
	text, ok := xmlscan.DecodeUTF16(s)
	if !ok {
		w.WriteString("not UTF-16\n")
		return nil
	}
	n, _ := xmlscan.UTF16Size(s)
	fmt.Fprintf(w, "%d\n", n)
	return runXML([]byte(xmlscan.DeclareUTF8(text)), w)
}

// runZip opens b as a package, reads everything in it, then writes the
// package with a changed part.
func runZip(b []byte, w *bytes.Buffer) error {
	p, err := opc.OpenBytes(b, opc.Limits{MaxPartSize: maxOutput / 4, MaxTotalSize: maxOutput, MaxEntries: 1000})
	if err != nil {
		return err
	}
	for _, name := range p.Names() {
		part, err := p.Part(name)
		if err != nil {
			fmt.Fprintf(w, "%s: %v\n", name, err)
			continue
		}
		data, err := part.Original()
		if err != nil {
			fmt.Fprintf(w, "%s: %v\n", name, err)
			continue
		}
		fmt.Fprintf(w, "%s %d %x\n", name, len(data), sum(data))
		if ct, err := part.ContentType(); err != nil {
			fmt.Fprintf(w, " type: %v\n", err)
		} else {
			fmt.Fprintf(w, " type %s\n", ct)
		}
		if p.IsXML(name) {
			if _, err := part.Tree(); err != nil {
				fmt.Fprintf(w, " tree: %v\n", err)
			}
		}
		if !strings.HasSuffix(name, ".rels") {
			dumpRels(w, p, name)
		}
	}
	for _, note := range p.Notes() {
		fmt.Fprintf(w, "note %s\n", note)
	}
	if names := p.Names(); len(names) > 0 {
		if part, err := p.Part(names[len(names)/2]); err == nil {
			part.SetBytes([]byte("<changed/>"))
		}
	}
	var out bytes.Buffer
	if err := p.WriteZip(&out); err != nil {
		return err
	}
	fmt.Fprintf(w, "archive %d %x", out.Len(), sum(out.Bytes()))
	return nil
}

// dumpRels writes a part's relationships and the parts they lead to.
func dumpRels(w *bytes.Buffer, p *opc.Package, name string) {
	rels, err := p.Rels(name)
	if err != nil {
		fmt.Fprintf(w, " rels: %v\n", err)
		return
	}
	for _, r := range rels.All() {
		target, err := rels.TargetPart(r)
		fmt.Fprintf(w, " rel %s %s %s", r.ID, r.Type, target)
		if err != nil {
			fmt.Fprintf(w, " %v", err)
		}
		w.WriteByte('\n')
	}
}

// runInflate decompresses b as raw DEFLATE, up to maxOutput bytes.
func runInflate(b []byte, w *bytes.Buffer) error {
	_, err := io.Copy(w, io.LimitReader(flate.NewReader(bytes.NewReader(b)), maxOutput))
	return err
}

// deflateLevels are the levels the port has: Go's others are never used here.
var deflateLevels = []int{-2, -1, 0, 5, 6, 7, 8, 9}

// runDeflate compresses b at the level its hash picks.
func runDeflate(b []byte, w *bytes.Buffer) error {
	level := deflateLevels[sum(b)%uint64(len(deflateLevels))]
	z, err := flate.NewWriter(w, level)
	if err != nil {
		return err
	}
	if _, err := z.Write(b); err != nil {
		return err
	}
	return z.Close()
}

// runImage decodes b as a picture and sums its pixels.
func runImage(b []byte, w *bytes.Buffer) error {
	cfg, format, err := image.DecodeConfig(bytes.NewReader(b))
	if err != nil {
		return err
	}
	fmt.Fprintf(w, "%s %dx%d\n", format, cfg.Width, cfg.Height)
	if cfg.Width < 0 || cfg.Height < 0 || cfg.Width > 2048 || cfg.Height > 2048 {
		return nil
	}
	m, _, err := image.Decode(bytes.NewReader(b))
	if err != nil {
		return err
	}
	r := m.Bounds()
	pix := make([]byte, 0, r.Dx()*r.Dy()*8)
	for y := r.Min.Y; y < r.Max.Y; y++ {
		for x := r.Min.X; x < r.Max.X; x++ {
			c0, c1, c2, c3 := m.At(x, y).RGBA()
			for _, c := range []uint32{c0, c1, c2, c3} {
				pix = append(pix, byte(c), byte(c>>8))
			}
		}
	}
	fmt.Fprintf(w, "%d %d %d %d %x", r.Min.X, r.Min.Y, r.Max.X, r.Max.Y, sum(pix))
	return nil
}

// runHTML parses b as HTML and writes the tree and its offsets.
func runHTML(b []byte, w *bytes.Buffer, document, strict bool) error {
	n, err := htmlx.ParseHTML(string(b), htmlx.Options{Document: document, Strict: strict})
	if err != nil {
		return err
	}
	w.WriteString(htmlx.Dump(n))
	offsets(w, n)
	return nil
}

// offsets writes the source offsets of a tree; the parser bounds its depth.
func offsets(w *bytes.Buffer, n *htmlx.Node) {
	fmt.Fprintf(w, "%d %d %d;", n.Off, n.Start, n.End)
	for _, k := range n.Kids {
		offsets(w, k)
	}
}

// sum is the FNV-1a hash of b.
func sum(b []byte) uint64 {
	h := fnv.New64a()
	h.Write(b)
	return h.Sum64()
}
