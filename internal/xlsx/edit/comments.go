package edit

import (
	"path"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// The parts of a sheet's legacy comments (comment.add, comment.set,
// comment.delete): the comments part, the legacy VML drawing whose note
// shapes Excel shows them with, and the sheet's relationships to both.
// Both parts are small and replaced whole (SetPartText), declared in the
// write set.

// RelPart is an internal relationship of the sheet and the part it
// targets.
type RelPart struct {
	RID, Part string
}

// RelParts returns the sheet's internal relationships whose type is
// relType (ctypes.Is), in order, with their target parts (a target that
// does not resolve is left out). The error is the relationships part
// failing to parse.
func (s *Sheet) RelParts(relType string) ([]RelPart, error) {
	rels, err := s.w.pkg.Rels(s.ref.Part)
	if err != nil {
		return nil, err
	}
	var out []RelPart
	for _, r := range rels.All() {
		if r.External() || !ctypes.Is(r.Type, relType) {
			continue
		}
		p, err := rels.TargetPart(r)
		if err != nil {
			continue
		}
		out = append(out, RelPart{RID: r.ID, Part: p})
	}
	return out, nil
}

// RelTypeSuffix returns the sheet's internal relationships whose type
// ends with suffix ("/threadedComment": a type the ctypes table does not
// list), as RelParts does.
func (s *Sheet) RelTypeSuffix(suffix string) ([]RelPart, error) {
	rels, err := s.w.pkg.Rels(s.ref.Part)
	if err != nil {
		return nil, err
	}
	var out []RelPart
	for _, r := range rels.All() {
		if r.External() || len(r.Type) < len(suffix) || r.Type[len(r.Type)-len(suffix):] != suffix {
			continue
		}
		p, err := rels.TargetPart(r)
		if err != nil {
			continue
		}
		out = append(out, RelPart{RID: r.ID, Part: p})
	}
	return out, nil
}

// partsDir is the directory beside the sheet's own (the sheet's
// /xl/worksheets/sheet1.xml gives /xl), where Excel keeps comments
// parts, and the relative target prefix that reaches it from the sheet
// ("../"; "" for a sheet at the package root).
func (s *Sheet) partsDir() (dir, prefix string) {
	d := path.Dir(s.ref.Part)
	if d == "/" {
		return "/", ""
	}
	return path.Dir(d), "../"
}

// AddCommentsPart adds a comments part holding text beside the sheet's
// directory, named as Excel names them (commentsN.xml, the first free
// N), with its content type override and the sheet's comments
// relationship, and returns the part and the relationship id.
func (s *Sheet) AddCommentsPart(text string) (part, rid string, err error) {
	dir, prefix := s.partsDir()
	n := 1
	for s.w.pkg.Has(path.Join(dir, "comments"+strconv.Itoa(n)+".xml")) {
		n++
	}
	base := "comments" + strconv.Itoa(n) + ".xml"
	part = path.Join(dir, base)
	if err := s.w.AddPart(part, []byte(text), ctypes.CTSpreadsheetmlComments); err != nil {
		return "", "", err
	}
	rid, err = s.addRel(ctypes.RelComments, prefix+base)
	return part, rid, err
}

// AddVMLPart adds a VML drawing holding text in the drawings directory
// beside the sheet's (drawings/vmlDrawingN.vml, the first free N), with
// the sheet's vmlDrawing relationship, and returns the part and the
// relationship id. The part's content type is the package's Default
// for the vml extension when it has one (as Excel writes it), else an
// override.
func (s *Sheet) AddVMLPart(text string) (part, rid string, err error) {
	dir, prefix := s.partsDir()
	n := 1
	for s.w.pkg.Has(path.Join(dir, "drawings", "vmlDrawing"+strconv.Itoa(n)+".vml")) {
		n++
	}
	base := "drawings/vmlDrawing" + strconv.Itoa(n) + ".vml"
	part = path.Join(dir, base)
	if err := s.w.AddPart(part, []byte(text), ctypes.CTVmlDrawing); err != nil {
		return "", "", err
	}
	rid, err = s.addRel(ctypes.RelVmlDrawing, prefix+base)
	return part, rid, err
}

// addRel adds an internal relationship of relType to target (relative
// to the sheet) to the sheet's relationships, creating the part when
// the sheet has none, declared in the write set.
func (s *Sheet) addRel(relType, target string) (string, error) {
	rels, err := s.declareRels()
	if err != nil {
		return "", err
	}
	return rels.Add(relType, target, false)
}

// declareRels returns the sheet's relationships, declared in the write
// set before a relationship is added to them. When the sheet has no
// relationships part yet (the first Add creates it), the content types
// are declared too and the part is recorded in newRels, so that Finish
// drops it when the plan leaves it empty (dropEmptyNewRels).
func (s *Sheet) declareRels() (*opc.Rels, error) {
	rels, err := s.w.pkg.Rels(s.ref.Part)
	if err != nil {
		return nil, err
	}
	s.w.core.DeclarePart(rels.Name())
	if !s.w.pkg.Has(rels.Name()) {
		s.w.core.DeclarePart(opc.ContentTypesName)
		if s.w.newRels == nil {
			s.w.newRels = map[string]string{}
		}
		s.w.newRels[rels.Name()] = s.ref.Part
	}
	return rels, nil
}

// DropRelPart removes the sheet's relationship rid and the part it
// targets (with its content type override). The relationships part
// stays, even when it is left empty: opc keeps a sheet's relationships
// as one object for the whole plan, so a part deleted here could not
// take a later op's relationship.
func (s *Sheet) DropRelPart(rid, part string) error {
	s.noteTableDrop(rid, part)
	if err := s.RemoveRel(rid); err != nil {
		return err
	}
	if s.w.pkg.Has(part) {
		return s.w.DeletePart(part)
	}
	return nil
}

// PartsOfType returns the parts of the package whose content type is
// ct, in package order.
func (w *Workspace) PartsOfType(ct string) ([]string, error) {
	types, err := w.pkg.ContentTypes()
	if err != nil {
		return nil, err
	}
	var out []string
	for _, name := range w.pkg.Names() {
		if t, ok := types.Lookup(name); ok && t == ct {
			out = append(out, name)
		}
	}
	return out, nil
}
