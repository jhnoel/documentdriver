// Package coreprops reads and writes a package's core properties, the
// OPC part (ECMA-376 Part 2, section 11) Office keeps at
// docProps/core.xml: title, subject, creator, keywords, description,
// last modified by, revision, category, content status, created and
// modified. It is part of the shared engine and imports no format; each
// CLI shows the read model in its read summary and writes through Set
// inside its own plan transaction.
//
// The part is found through the package relationship whose type ends in
// /core-properties (ctypes.RelMetadataCoreProperties; Office-authored
// files in the corpora also use the officeDocument spelling, which
// ctypes.Is accepts), never by name. The read model holds only what the
// part says: an element that is absent is absent, an empty one is "",
// and a value is its decoded text, never normalised.
//
// Child order: CT_CoreProperties is an xsd:all (opc-coreProperties.xsd,
// the pinned ECMA-376 Part 2 schema the conformance gate loads), so any
// order is valid and there is no order table to read; a new element is
// placed at the end of the root (edit.Into), and a new part lists its
// elements in this package's field order, which is the order Office
// writes (see Fields).
package coreprops

import (
	"fmt"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// The namespaces of the core properties part, as Office declares them on
// its root.
const (
	NSCore     = "http://schemas.openxmlformats.org/package/2006/metadata/core-properties"
	NSDC       = "http://purl.org/dc/elements/1.1/"
	NSDCTerms  = "http://purl.org/dc/terms/"
	NSDCMIType = "http://purl.org/dc/dcmitype/"
	NSXSI      = "http://www.w3.org/2001/XMLSchema-instance"
)

// Field is one core property: its key in read and plans (cli.Snake of the
// element's local name), its element, and whether
// document.set_properties writes it.
type Field struct {
	Key      string
	Space    string
	Prefix   string
	Local    string
	Writable bool
}

// Fields are the core properties read shows, in the order Office writes
// them (corpus/repos/shapecrawler/ShapeCrawler.Tests/Assets/018.pptx,
// corpus/xlsx/repos/open-xml-sdk/test/DocumentFormat.OpenXml.Tests.Assets/
// assets/TestFiles/missingcalcchainpart.xlsx and
// ooxmlexport/custom-properties.docx of DOCX_CORPUS each list title,
// subject, creator, keywords, ..., created, modified, category,
// contentStatus in this order). last_modified_by, revision, created and
// modified record what an application did; the tool never decides them,
// so document.set_properties does not write them.
var Fields = []Field{
	{Key: "title", Space: NSDC, Prefix: "dc", Local: "title", Writable: true},
	{Key: "subject", Space: NSDC, Prefix: "dc", Local: "subject", Writable: true},
	{Key: "creator", Space: NSDC, Prefix: "dc", Local: "creator", Writable: true},
	{Key: "keywords", Space: NSCore, Prefix: "cp", Local: "keywords", Writable: true},
	{Key: "description", Space: NSDC, Prefix: "dc", Local: "description", Writable: true},
	{Key: cli.Snake("lastModifiedBy"), Space: NSCore, Prefix: "cp", Local: "lastModifiedBy"},
	{Key: "revision", Space: NSCore, Prefix: "cp", Local: "revision"},
	{Key: "created", Space: NSDCTerms, Prefix: "dcterms", Local: "created"},
	{Key: "modified", Space: NSDCTerms, Prefix: "dcterms", Local: "modified"},
	{Key: "category", Space: NSCore, Prefix: "cp", Local: "category", Writable: true},
	{Key: cli.Snake("contentStatus"), Space: NSCore, Prefix: "cp", Local: "contentStatus", Writable: true},
}

// Props is the read model: each property's value, present only when the
// part holds its element (and the element holds text only). Get and
// Pairs read it by key.
type Props struct {
	values map[string]string
}

// Get returns the value of the property key and whether the part holds
// it.
func (p Props) Get(key string) (string, bool) {
	v, ok := p.values[key]
	return v, ok
}

// Len returns the number of properties present.
func (p Props) Len() int { return len(p.values) }

// Pairs returns the present properties as key and value, in Fields
// order.
func (p Props) Pairs() [][2]string {
	var out [][2]string
	for _, f := range Fields {
		if v, ok := p.values[f.Key]; ok {
			out = append(out, [2]string{f.Key, v})
		}
	}
	return out
}

// Map returns the present properties by key (a new map).
func (p Props) Map() map[string]string {
	out := make(map[string]string, len(p.values))
	for k, v := range p.values {
		out[k] = v
	}
	return out
}

// Note is a fact read could not derive: the part (without a leading
// slash, as read shows parts) and why.
type Note struct {
	At, Reason string
}

// Locate returns the name of the core properties part: the target of
// the package's one internal relationship of the OPC core-properties
// type (or, when it has none, of its one relationship of another
// spelling ending in /core-properties), or "" when there is none. It fails when the package relationships
// cannot be read, when there are several, or when the target is not a
// part of the package.
func Locate(pkg *opc.Package) (string, error) {
	rels, err := pkg.Rels("/")
	if err != nil {
		return "", &readError{msg: "the package relationships cannot be read: " + cli.Explain(err), err: err}
	}
	// The OPC type first (ECMA-376 Part 2); another spelling only when
	// the package relates none by it: Word files in DOCX_CORPUS such as
	// ooxmlexport/zoom.docx relate a second part (docProps/core1.xml) by
	// the officedocument spelling beside the OPC one.
	var exact, other []opc.Relationship
	for _, r := range rels.All() {
		switch {
		case r.External():
		case r.Type == ctypes.RelMetadataCoreProperties:
			exact = append(exact, r)
		case ctypes.Is(r.Type, ctypes.RelMetadataCoreProperties):
			other = append(other, r)
		}
	}
	found := exact
	if len(found) == 0 {
		found = other
	}
	switch len(found) {
	case 0:
		return "", nil
	case 1:
	default:
		return "", fmt.Errorf("the package relates %d core properties parts; it may have one", len(found))
	}
	name, err := rels.TargetPart(found[0])
	if err != nil {
		return "", &readError{msg: "the core properties relationship's target cannot be resolved: " + cli.Explain(err), err: err}
	}
	if !pkg.Has(name) {
		return "", fmt.Errorf("the core properties relationship names %s, which the package does not hold", name)
	}
	return name, nil
}

// Read returns the package's core properties. ok is false when the
// package has none or they cannot be read; notes say what was left out
// (an unreadable part, or a property that cannot be read on its own),
// so a damaged part never fails the read.
func Read(pkg *opc.Package) (p Props, ok bool, notes []Note) {
	name, err := Locate(pkg)
	if err != nil {
		return Props{}, false, []Note{{At: "_rels/.rels", Reason: err.Error()}}
	}
	if name == "" {
		return Props{}, false, nil
	}
	at := trimSlash(name)
	doc, err := partTree(pkg, name)
	if err != nil {
		return Props{}, false, []Note{{At: at, Reason: unreadablePart(err)}}
	}
	p, bad, err := fromDoc(doc)
	if err != nil {
		return Props{}, false, []Note{{At: at, Reason: err.Error()}}
	}
	for _, b := range bad {
		notes = append(notes, Note{At: at, Reason: b})
	}
	return p, true, notes
}

// partTree returns the parsed core properties part name of pkg.
func partTree(pkg *opc.Package, name string) (*tree.Document, error) {
	pt, err := pkg.Part(name)
	if err != nil {
		return nil, err
	}
	return pt.Tree()
}

// unreadablePart says why the core properties part cannot be read, from
// the error reading or parsing it: what is wrong, in words (cli.Explain:
// not well formed at a line, a safety limit), with the part's name and
// no internal error chain.
func unreadablePart(err error) string {
	return "the core properties part cannot be read: " + cli.Explain(err)
}

// readError is a fault Locate found: Error says it in words, without
// the engine's error chain; Unwrap keeps the cause for errors.Is (a
// safety limit).
type readError struct {
	msg string
	err error
}

// Error returns the fault in words.
func (e *readError) Error() string { return e.msg }

// Unwrap returns the cause.
func (e *readError) Unwrap() error { return e.err }

// Parse returns the core properties of a core properties part's bytes,
// with the reasons for each property left out. It fails when the bytes
// are not a well-formed cp:coreProperties.
func Parse(b []byte) (Props, []string, error) {
	doc, err := tree.Parse(b)
	if err != nil {
		return Props{}, nil, fmt.Errorf("the core properties part cannot be read: %w", err)
	}
	return fromDoc(doc)
}

// fromDoc reads the properties of a parsed core properties part.
func fromDoc(doc *tree.Document) (Props, []string, error) {
	root, err := rootOf(doc)
	if err != nil {
		return Props{}, nil, err
	}
	p := Props{values: map[string]string{}}
	var bad []string
	for _, f := range Fields {
		e, err := find(root, f)
		switch {
		case err != nil:
			bad = append(bad, err.Error())
		case e != nil:
			p.values[f.Key] = e.Text()
		}
	}
	return p, bad, nil
}

// rootOf returns the cp:coreProperties root of doc, or why it is not
// one.
func rootOf(doc *tree.Document) (*tree.Node, error) {
	root := doc.Root()
	if root == nil || !root.Is(NSCore, "coreProperties") {
		name := "nothing"
		if root != nil {
			name = "<" + root.Name() + ">"
		}
		return nil, fmt.Errorf("the core properties part's root is %s, not cp:coreProperties", name)
	}
	return root, nil
}

// find returns the element of field f in root (nil when absent), or why
// it cannot be read: the schema allows one of each, holding text.
func find(root *tree.Node, f Field) (*tree.Node, error) {
	var found *tree.Node
	for e := range root.ElementsSeq() {
		if !e.Is(f.Space, f.Local) {
			continue
		}
		if found != nil {
			return nil, fmt.Errorf("%s is left out: the part holds more than one %s:%s", f.Key, f.Prefix, f.Local)
		}
		found = e
	}
	if found != nil && found.HasElements() {
		return nil, fmt.Errorf("%s is left out: %s:%s holds elements, not only text", f.Key, f.Prefix, f.Local)
	}
	return found, nil
}

// trimSlash returns a part name without its leading slash.
func trimSlash(name string) string {
	if len(name) > 0 && name[0] == '/' {
		return name[1:]
	}
	return name
}
