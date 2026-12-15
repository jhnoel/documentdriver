package opc

import (
	"errors"
	"fmt"
	"strings"
	"unicode/utf8"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// ContentTypes is the [Content_Types].xml stream, edited through its tree.
// Element and attribute names are matched in the namespace of the stream's
// own root element.
type ContentTypes struct {
	doc  *tree.Document
	root *tree.Node
	ns   string
	bad  bool // the root is not Types: reads find nothing, writes fail
	// badRoot is the root element's name as written ("(none)" for no
	// root) when bad.
	badRoot string
	// idx answers lookups while the stream is unmodified (see index).
	idx *ctIndex
}

// ctIndex maps the stream's Override part names (by PartKey) and Default
// extensions (by casefold.Simple, which equates exactly the strings
// strings.EqualFold does on valid UTF-8) to the first element of each in
// document order.
type ctIndex struct {
	overrides map[string]*tree.Node
	defaults  map[string]*tree.Node
	// rawExt: some Default's extension is not valid UTF-8, where
	// strings.EqualFold matches what casefold.Simple keeps apart, so
	// Defaults are found by walking (find).
	rawExt bool
}

// ErrContentTypes is returned when an operation would have to register a
// part's type in a content types stream whose root is not Types. The
// stream itself is never a reason to fail a save: a plan that adds no
// part copies it through byte for byte. Operations that add parts check
// RegistersTypes before doing any work.
var ErrContentTypes = errors.New("opc: the content types stream's root is not Types, so no part can be registered in it")

// RegistersTypes reports, before any work is done, whether parts can be
// registered in the package's content types stream: nil, or an error
// wrapping ErrContentTypes for a stream whose root is not Types (or one
// that does not parse). An operation that would add a part calls it first
// and refuses up front.
func (p *Package) RegistersTypes() error {
	ct, err := p.ContentTypes()
	if err != nil {
		return fmt.Errorf("%w: %w", ErrContentTypes, err)
	}
	if ct.bad {
		return &ContentTypesError{Root: ct.badRoot}
	}
	return nil
}

// ContentTypesError is the error for a content types stream no part can
// be registered in: one whose root is not Types (Root names it), or one
// that is missing or does not parse (Err; ContentTypes returns it then). It matches
// ErrContentTypes with errors.Is.
type ContentTypesError struct {
	// Root is the root element's name as written, "(none)" for a
	// stream without one; "" when the stream does not parse.
	Root string
	// Err is why the stream does not parse; nil when it parses.
	Err error
}

// Error returns ErrContentTypes' text for a wrong root, else the parse
// error's.
func (e *ContentTypesError) Error() string {
	if e.Err != nil {
		return e.Err.Error()
	}
	return ErrContentTypes.Error()
}

// Is reports whether target is ErrContentTypes.
func (e *ContentTypesError) Is(target error) bool { return target == ErrContentTypes }

// Unwrap returns the parse error.
func (e *ContentTypesError) Unwrap() error { return e.Err }

// Detail says what is wrong with the stream in words for a reader of
// the contract's errors: no package prefix, no file path.
func (e *ContentTypesError) Detail() string {
	var se *tree.SyntaxError
	switch {
	case errors.As(e.Err, &se):
		return fmt.Sprintf("the content types stream [Content_Types].xml is not well-formed XML (line %d: %s)", se.Line, se.Msg)
	case errors.Is(e.Err, ErrNoPart):
		return "the package has no content types stream [Content_Types].xml"
	case e.Err != nil:
		return "the content types stream [Content_Types].xml cannot be read"
	}
	return "the content types stream [Content_Types].xml has the root " + e.Root + ", not Types"
}

// Explain is Detail: what is wrong with the stream, for cli.Explain.
func (e *ContentTypesError) Explain() string { return e.Detail() }

// ContentTypes parses and returns the package's content types stream. A
// stream that is missing or does not parse is a *ContentTypesError
// (errors.Is ErrContentTypes; a missing one also ErrNoPart), unless
// reading it tripped a safety limit (ErrLimit).
func (p *Package) ContentTypes() (*ContentTypes, error) {
	if p.ct != nil {
		return p.ct, nil
	}
	pt, err := p.Part(ContentTypesName)
	if err != nil {
		return nil, &ContentTypesError{Err: err}
	}
	doc, err := pt.Tree()
	if err != nil {
		if errors.Is(err, ErrLimit) {
			return nil, err
		}
		return nil, &ContentTypesError{Err: err}
	}
	root := doc.Root()
	if root == nil || root.Local() != "Types" {
		// A pre-existing defect: the stream reads as declaring nothing,
		// and writing into it is refused (ErrContentTypes).
		name := "(none)"
		if root != nil {
			name = "<" + root.Name() + ">"
		}
		p.notes = append(p.notes, "content types root is "+name+", not Types: no content types are read from it")
		p.ct = &ContentTypes{doc: doc, bad: true, badRoot: name}
		return p.ct, nil
	}
	p.ct = &ContentTypes{doc: doc, root: root, ns: root.Space()}
	return p.ct, nil
}

// index returns the stream's index, building it on the first call, while
// the stream's tree is unmodified, and nil once anything in it changed.
// A tree's modified mark is set by every edit, whoever makes it (these
// methods or a direct edit of the part's tree), and is never cleared, so
// an index built from an unmodified tree is exact for as long as the tree
// stays unmodified: n lookups on a stream that nothing edits cost one
// walk instead of n. Once modified, lookups walk the children (find).
func (c *ContentTypes) index() *ctIndex {
	if c.bad || c.doc.Modified() {
		c.idx = nil
		return nil
	}
	if c.idx == nil {
		x := &ctIndex{overrides: map[string]*tree.Node{}, defaults: map[string]*tree.Node{}}
		for e := range c.root.ElementsSeq() {
			switch {
			case e.Is(c.ns, "Override"):
				pn, _ := e.Attr("PartName")
				if k := PartKey(pn); x.overrides[k] == nil {
					x.overrides[k] = e
				}
			case e.Is(c.ns, "Default"):
				ext, _ := e.Attr("Extension")
				x.rawExt = x.rawExt || !utf8.ValidString(ext)
				if k := casefold.Simple(ext); x.defaults[k] == nil {
					x.defaults[k] = e
				}
			}
		}
		c.idx = x
	}
	return c.idx
}

// find returns the first child of the root named local whose attribute
// key matches val under eq, walking the children without building a list
// of them.
func (c *ContentTypes) find(local, key, val string, eq func(attr, val string) bool) *tree.Node {
	for e := range c.root.ElementsSeq() {
		if !e.Is(c.ns, local) {
			continue
		}
		if a, _ := e.Attr(key); eq(a, val) {
			return e
		}
	}
	return nil
}

// sameKey reports whether part name attr has PartKey key. For ASCII
// names, where PartKey lowers only the ASCII letters, it compares without
// allocating.
func sameKey(attr, key string) bool {
	if !ascii.Valid(attr) || !ascii.Valid(key) {
		return PartKey(attr) == key
	}
	if !strings.HasPrefix(attr, "/") {
		return strings.HasPrefix(key, "/") && ascii.EqualFold(attr, key[1:])
	}
	return ascii.EqualFold(attr, key)
}

// defaultEl returns the Default element for ext (compared
// case-insensitively), or nil when absent or the stream is bad.
func (c *ContentTypes) defaultEl(ext string) *tree.Node {
	if c.bad {
		return nil
	}
	if x := c.index(); x != nil && !x.rawExt && utf8.ValidString(ext) {
		return x.defaults[casefold.Simple(ext)]
	}
	return c.find("Default", "Extension", ext, strings.EqualFold)
}

// Default returns the content type registered for a file extension
// (compared case-insensitively).
func (c *ContentTypes) Default(ext string) (string, bool) {
	if e := c.defaultEl(ext); e != nil {
		v, _ := e.Attr("ContentType")
		return v, true
	}
	return "", false
}

// override returns the Override element for name, or nil when absent or the stream is bad.
func (c *ContentTypes) override(name string) *tree.Node {
	if c.bad {
		return nil
	}
	key := PartKey(name)
	if x := c.index(); x != nil {
		return x.overrides[key]
	}
	return c.find("Override", "PartName", key, sameKey)
}

// Override returns the content type given to a part by an Override.
func (c *ContentTypes) Override(name string) (string, bool) {
	if e := c.override(name); e != nil {
		return e.Attr("ContentType")
	}
	return "", false
}

// Lookup returns a part's content type: its Override, else the Default for
// its extension.
func (c *ContentTypes) Lookup(name string) (string, bool) {
	if t, ok := c.Override(name); ok {
		return t, true
	}
	return c.Default(extension(name))
}

// SetOverride sets a part's Override, adding one after the last Override
// (or the last child) if there is none.
func (c *ContentTypes) SetOverride(name, contentType string) error {
	if c.bad {
		return &ContentTypesError{Root: c.badRoot}
	}
	if !strings.HasPrefix(name, "/") {
		name = "/" + name
	}
	if e := c.override(name); e != nil {
		return e.SetAttr("ContentType", contentType)
	}
	return c.insert("Override", "PartName", name, contentType)
}

// SetDefault sets the Default for an extension, adding one after the last
// Default if there is none.
func (c *ContentTypes) SetDefault(ext, contentType string) error {
	if c.bad {
		return &ContentTypesError{Root: c.badRoot}
	}
	if e := c.defaultEl(ext); e != nil {
		return e.SetAttr("ContentType", contentType)
	}
	return c.insert("Default", "Extension", ext, contentType)
}

// insert adds <local key="val" ContentType="ct"/> after the last sibling of
// the same kind, else after the last element child.
func (c *ContentTypes) insert(local, key, val, ct string) error {
	el, err := tree.NewElement(c.ns, c.root.Prefix(), local)
	if err != nil {
		return err
	}
	if err := el.SetAttr(key, val); err != nil {
		return err
	}
	if err := el.SetAttr("ContentType", ct); err != nil {
		return err
	}
	return insertAfterLast(c.root, el, func(e *tree.Node) bool { return e.Is(c.ns, local) })
}

// RemoveDefault removes the Default for an extension (compared
// case-insensitively). It reports whether there was one.
func (c *ContentTypes) RemoveDefault(ext string) bool {
	if e := c.defaultEl(ext); e != nil {
		return e.Remove() == nil
	}
	return false
}

// RemoveOverride removes a part's Override. It reports whether there was
// one.
func (c *ContentTypes) RemoveOverride(name string) bool {
	if e := c.override(name); e != nil {
		return e.Remove() == nil
	}
	return false
}

// insertAfterLast inserts el after the last element child of parent that
// satisfies like, else after the last element child, else as the first
// child.
func insertAfterLast(parent, el *tree.Node, like func(*tree.Node) bool) error {
	var last, lastAny *tree.Node
	for e := parent.LastChild(); e != nil && last == nil; e = e.PrevSibling() {
		if e.Kind() != tree.ElementNode {
			continue
		}
		if lastAny == nil {
			lastAny = e
		}
		if like(e) {
			last = e
		}
	}
	switch {
	case last != nil:
		return parent.InsertAfter(el, last)
	case lastAny != nil:
		return parent.InsertAfter(el, lastAny)
	}
	return parent.AppendChild(el)
}
