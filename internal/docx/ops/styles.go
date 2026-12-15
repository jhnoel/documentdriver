package ops

import (
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/build"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// StyleDefinition names a new document style by its Word style id.
type StyleDefinition struct {
	ID      string  `json:"id" doc:"A new style id, also used as its name."`
	Type    *string `json:"type" default:"null" enum:"paragraph,character" schema:"w:ST_StyleType" doc:"Style type, paragraph by default."`
	BasedOn *string `json:"based_on" default:"null" doc:"Existing or earlier style id of the same type."`
	CSS     string  `json:"css" doc:"Paragraph and run CSS declarations."`
}

// kind resolves the optional type of a new style.
func (s StyleDefinition) kind() string {
	if s.Type != nil {
		return *s.Type
	}
	return "paragraph"
}

// styleErrors checks definitions independently of the document.
func (p *Plan) styleErrors() []*Diagnostic {
	var errs []*Diagnostic
	if len(p.Styles) > 0 && p.ChangeMode == ModeTrack {
		errs = append(errs, &Diagnostic{Code: "refused_in_mode", Path: "styles", Message: "Word cannot track style creation. Define styles in a direct plan."})
	}
	seen := map[string]bool{}
	for i, s := range p.Styles {
		path := cli.Index("styles", i)
		key := casefold.Simple(s.ID)
		if !cli.ValidAlias(s.ID) || len(s.ID) > 253 || seen[key] {
			errs = append(errs, &Diagnostic{Code: "invalid_plan", Path: path + ".id", Message: "use a unique style id matching [A-Za-z_][A-Za-z_0-9]* up to 253 characters"})
		}
		seen[key] = true
		if s.kind() != "paragraph" && s.kind() != "character" {
			errs = append(errs, &Diagnostic{Code: "invalid_plan", Path: path + ".type", Message: "expected paragraph or character"})
		}
		if s.BasedOn != nil && (*s.BasedOn == "" || !xmlscan.ValidChars(*s.BasedOn)) {
			errs = append(errs, &Diagnostic{Code: "invalid_plan", Path: path + ".based_on", Message: "expected a style id"})
		}
		_, err := html.StyleFormat(s.CSS, s.kind() == "character")
		if err != nil || !xmlscan.ValidChars(s.CSS) {
			msg := "invalid XML characters in style CSS"
			if err != nil {
				msg = err.Error()
			}
			errs = append(errs, &Diagnostic{Code: "invalid_plan", Path: path + ".css", Message: msg})
		}
	}
	return errs
}

// DefineStyles installs all definitions in the same transaction as their uses.
// Refuse ambiguous or misplaced parts rather than adding a second styles part.
func (p *Plan) DefineStyles(ws *docxedit.Workspace) error {
	env := Env{WS: ws}
	name := "/" + env.stylesPart()
	pkg := ws.Package()
	rels, err := pkg.Rels(ws.DocumentPart())
	if err != nil {
		return Unreadable("styles", "the plan's styles cannot be defined: the document's relationships cannot be read", FaultText(err))
	}
	found := false
	for _, r := range rels.All() {
		if !ctypes.Is(r.Type, ctypes.RelStyles) {
			continue
		}
		target, err := rels.TargetPart(r)
		if err != nil || r.External() || found || target != name || !pkg.Has(name) {
			return Unreadable("styles", "the plan's styles cannot be defined: the document has no single styles part", "the main document's styles relationships do not name exactly "+strings.TrimPrefix(name, "/"))
		}
		found = true
	}
	if !found {
		if pkg.Has(name) {
			return Unreadable("styles", "the plan's styles cannot be defined: the document's styles part is not related to it", strings.TrimPrefix(name, "/")+" exists without a styles relationship")
		}
		// AddPart writes it in the main document's conformance class.
		if _, err := ws.AddPart(ctypes.RelStyles, ctypes.CTWordprocessingmlStyles, name, `<w:styles xmlns:w="`+model.NSW+`"/>`); err != nil {
			return Unreadable("styles", "the plan's styles cannot be defined: a styles part cannot be added", FaultText(err))
		}
	}
	h, err := ws.Core().Part(name)
	if err != nil || !docxedit.WML.Is(h.Elem(0), "styles") {
		return Unreadable("styles", "the plan's styles cannot be defined: the document's styles cannot be read", rootFault(name, err, "w:styles"))
	}
	if err := ws.Core().EnsureRootNamespace(name, "w", h.Elem(0).Space(), false); err != nil {
		return Unreadable("styles", "the plan's styles cannot be defined: the styles part cannot declare the WordprocessingML namespace", FaultText(err))
	}
	taken := map[string]bool{}
	// A new definition must not silently activate an unresolved reference in
	// an unrelated paragraph, numbering level, or another style.
	parts, err := ws.StoryParts()
	if err != nil {
		return Unreadable("styles", "the plan's styles cannot be defined: the document's parts cannot be listed", FaultText(err))
	}
	if num, ok, err := ws.NumberingPart(); err != nil {
		return Unreadable("styles", "the plan's styles cannot be defined: the document's list definitions (numbering) cannot be read", FaultText(err))
	} else if ok {
		parts = append(parts, num)
	}
	for _, part := range append(parts, name) {
		doc, err := ws.Tree(part)
		if err != nil {
			continue // A damaged story cannot contribute readable styles.
		}
		doc.Node().Walk(func(n *tree.Node) bool {
			if !model.IsElement(n) {
				return true
			}
			switch n.Local() {
			case "pStyle", "rStyle", "tblStyle", "basedOn", "next", "link", "styleLink", "numStyleLink":
				if docxedit.WML.Has(n) {
					taken[casefold.Simple(model.AttrOr(n, "val"))] = true
				}
			}
			return true
		})
	}
	kinds := map[string]string{}
	for n := range h.Elem(0).ChildrenSeq() {
		if !model.IsW(n, "style") {
			continue
		}
		id := model.AttrOr(n, "styleId")
		taken[casefold.Simple(id)] = true
		kind, ok := model.Attr(n, "type")
		if !ok {
			kind = "paragraph"
		}
		if _, exists := kinds[id]; exists {
			kind = ""
		}
		kinds[id] = kind
		if label := model.ChildW(n, "name"); label != nil {
			taken[casefold.Simple(model.AttrOr(label, "val"))] = true
		}
	}
	for i, s := range p.Styles {
		path := cli.Index("styles", i)
		if taken[casefold.Simple(s.ID)] {
			return reject("invalid_operation", path+".id", "style %q is already defined or referenced. Choose a new id.", s.ID)
		}
		if s.BasedOn != nil && kinds[*s.BasedOn] != s.kind() {
			return reject("invalid_operation", path+".based_on", "expected an existing or earlier %s style id, got %q", s.kind(), *s.BasedOn)
		}
		kinds[s.ID] = s.kind()
		if err := build.AddStyle(h, s.ID, s.kind(), s.BasedOn, s.CSS); err != nil {
			return refuseAt("operation_failed", path, "style "+strconv.Quote(s.ID)+" cannot be added", FaultText(err))
		}
	}
	return nil
}

// characterStyle looks up declared character styles once per operation.
func (env *Env) characterStyle(id string) bool {
	if env.characterStyles == nil {
		env.characterStyles = map[string]bool{}
		if x, ok := env.part(env.stylesPart()); ok && x.Root() != nil {
			for n := range x.Root().ChildrenSeq() {
				if model.IsW(n, "style") && model.AttrOr(n, "type") == "character" {
					env.characterStyles[model.AttrOr(n, "styleId")] = true
				}
			}
		}
	}
	return id != "" && env.characterStyles[id]
}
