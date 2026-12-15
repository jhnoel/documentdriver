package coreprops

import (
	"errors"
	"fmt"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// PartName is where a new core properties part goes: every
// Office-authored file of the four corpora that has the part keeps it
// there, related from the package as "docProps/core.xml".
const PartName = "/docProps/core.xml"

// newPart is a new core properties part with no properties: Office's
// declaration and root, with the five namespace declarations in Office's
// order (byte for byte the head of 999 PowerPoint files, such as
// corpus/repos/open-xml-sdk/test/DocumentFormat.OpenXml.Tests.Assets/
// assets/TestFiles/mcppt.pptx; 914 Excel files, such as
// corpus/xlsx/repos/open-xml-sdk/test/DocumentFormat.OpenXml.Tests.Assets/
// assets/TestFilesValidation/smtClean.xlsx; 1229 Word files, such as
// corpus/lo/ooxmlimport/tdf124398.docx of DOCX_CORPUS; and all 48 Visio
// files, such as corpus/vsdx/repos/vsdx-js/tests/DiagramWithStyles.vsdx).
const newPart = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n" +
	"<cp:coreProperties xmlns:cp=\"" + NSCore + "\" xmlns:dc=\"" + NSDC + "\" xmlns:dcterms=\"" + NSDCTerms +
	"\" xmlns:dcmitype=\"" + NSDCMIType + "\" xmlns:xsi=\"" + NSXSI + "\"></cp:coreProperties>"

// Values are the properties document.set_properties writes, by key (a
// Writable field's Key); a key that is absent keeps its value. "" writes
// an empty value.
type Values map[string]string

// Of returns the Values of document.set_properties's seven fields, in
// the operation's field order; a nil field is left out.
func Of(title, subject, creator, keywords, description, category, contentStatus *string) Values {
	v := Values{}
	for i, p := range []*string{title, subject, creator, keywords, description, category, contentStatus} {
		if p != nil {
			v[writable[i]] = *p
		}
	}
	return v
}

// writable are the keys document.set_properties writes, in its field
// order (Of's parameters).
var writable = []string{"title", "subject", "creator", "keywords", "description", "category", "content_status"}

// AddPart adds a new part of a content type to the package and relates
// it from the package with a relationship of type relType, each declared
// in the plan's write set: the format's edit layer, the only code that
// may add parts (internal/archtest). A layer whose adder relates nothing
// adds the relationship with Relate.
type AddPart func(name string, data []byte, contentType, relType string) error

// Relate adds a relationship of type relType from the package to part
// name, declaring the package relationships part in w.
func Relate(pkg *opc.Package, w *core.Workspace, relType, name string) error {
	rels, err := pkg.Rels("/")
	if err != nil {
		return err
	}
	w.DeclarePart(rels.Name())
	_, err = rels.Add(relType, trimSlash(name), false)
	return err
}

// Check returns the first value that cannot be written: a key that is
// not a writable property, or a value XML cannot hold. path is the key.
func Check(v Values) (msg, path string, bad bool) {
	if len(v) == 0 {
		return "document.set_properties takes at least one property", "", true
	}
	for _, f := range Fields {
		s, ok := v[f.Key]
		if !ok {
			continue
		}
		if !f.Writable {
			return f.Key + " is recorded by the application that saves the document and is not set by a plan", f.Key, true
		}
		if !xmlscan.ValidChars(s) {
			return f.Key + " holds a character XML cannot store (a control character other than tab, line feed or carriage return, or invalid UTF-8)", f.Key, true
		}
	}
	for k := range v {
		if field(k) == nil {
			return "unknown property " + k, k, true
		}
	}
	return "", "", false
}

// field returns the field of key, or nil.
func field(key string) *Field {
	for i := range Fields {
		if Fields[i].Key == key {
			return &Fields[i]
		}
	}
	return nil
}

// Set writes the values into pkg's core properties through w, the
// format's core workspace, adding the part (with addPart), its content
// type and its package relationship when the package has none. A value
// the part already holds writes nothing, so sending read's values back
// changes nothing; nothing is declared until something changes. It
// returns whether anything changed. Failures are *cli.Error:
// invalid_operation for a value Check refuses, unreadable_target when
// the part (or the property's element) cannot be read or the package
// cannot take a new part, each with the key as its path where one
// property is at fault. Core properties that cannot be read (an
// *UnreadableError) are refused at the operation with Refused as the
// message and what is wrong with the part as the detail.
func Set(pkg *opc.Package, w *core.Workspace, v Values, addPart AddPart) (bool, error) {
	if msg, path, bad := Check(v); bad {
		return false, &cli.Error{Code: cli.CodeInvalidOperation, Path: path, Message: msg}
	}
	name, err := Locate(pkg)
	if err != nil {
		return false, refuse(err)
	}
	var root *tree.Node
	if name != "" {
		doc, err := w.Tree(name)
		if err != nil {
			return false, refuse(partFault(name, err))
		}
		if root, err = rootOf(doc, name); err != nil {
			return false, refuse(err)
		}
	}
	type change struct {
		f   Field
		e   *tree.Node // nil: a new element
		val string
	}
	var changes []change
	for _, f := range Fields {
		val, ok := v[f.Key]
		if !ok {
			continue
		}
		var e *tree.Node
		if root != nil {
			if e, err = find(root, f, name); err != nil {
				return false, cli.Because(cli.CodeUnreadableTarget, f.Key, f.Key+" cannot be read in the document's properties, so document.set_properties cannot set it", err)
			}
		}
		if e != nil && e.Text() == val {
			continue
		}
		changes = append(changes, change{f, e, val})
	}
	if len(changes) == 0 {
		return false, nil
	}
	if name == "" {
		if name, err = create(pkg, addPart); err != nil {
			return false, err
		}
	}
	h, err := w.Part(name)
	if err != nil {
		return false, err
	}
	root = h.Elem(0)
	for _, c := range changes {
		if c.e != nil {
			if err := h.SetText(c.e, c.val); err != nil {
				return false, err
			}
			continue
		}
		frag := "<" + c.f.Prefix + ":" + c.f.Local + ">" + xmlscan.EscapeText(c.val) + "</" + c.f.Prefix + ":" + c.f.Local + ">"
		nodes, err := w.Parse(root, []byte(frag), map[string]string{c.f.Prefix: c.f.Space})
		if err != nil {
			return false, err
		}
		if len(nodes) != 1 {
			return false, errors.New("coreprops: a new property did not parse as one element")
		}
		if err := w.Insert(name, core.Into(root), nodes[0], nil); err != nil {
			return false, err
		}
	}
	return true, nil
}

// create adds an empty core properties part at PartName, registered and
// related from the package, and returns its name. It refuses before any
// change when the content types stream cannot register it, the package
// relationships cannot be read, or the name is taken by a part the
// package does not relate as its core properties.
func create(pkg *opc.Package, addPart AddPart) (string, error) {
	if err := pkg.RegistersTypes(); err != nil {
		e := &cli.Error{Code: cli.CodeUnreadableTarget, Message: "a core properties part must be added, but the package's content types cannot be edited safely", Detail: err.Error()}
		if ct, ok := errors.AsType[*opc.ContentTypesError](err); ok {
			e.Detail = ct.Detail()
		}
		return "", e
	}
	if _, err := pkg.Rels("/"); err != nil {
		return "", cli.Because(cli.CodeUnreadableTarget, "", "a core properties part must be added, but the package relationships cannot be read", err)
	}
	if pkg.Has(PartName) {
		return "", &cli.Error{Code: cli.CodeOperationFailed, Message: "a core properties part must be added, but " + trimSlash(PartName) + " exists and the package does not relate it as its core properties"}
	}
	if err := addPart(PartName, []byte(newPart), ctypes.CTPackageCoreProperties, ctypes.RelMetadataCoreProperties); err != nil {
		return "", fmt.Errorf("coreprops: %w", err)
	}
	return PartName, nil
}

// refuse is document.set_properties's refusal of core properties that
// cannot be read (err, an *UnreadableError): unreadable_target at the
// operation, Refused as its message and what is wrong as its detail.
func refuse(err error) error {
	return &cli.Error{Code: cli.CodeUnreadableTarget, Message: Refused, Detail: unreadableOf(err).Detail, Cause: err}
}
