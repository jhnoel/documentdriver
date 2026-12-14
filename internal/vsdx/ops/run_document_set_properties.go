package ops

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/ooxml/coreprops"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
)

// DocumentSetPropertiesSpec is document.set_properties: the drawing's
// core properties.
type DocumentSetPropertiesSpec struct {
	Title         *string `json:"title,omitempty" plan:"optional" doc:"The title (dc:title in docProps/core.xml), as read's properties show it; \"\" writes an empty one."`
	Subject       *string `json:"subject,omitempty" plan:"optional" doc:"The subject (dc:subject)."`
	Creator       *string `json:"creator,omitempty" plan:"optional" doc:"The author (dc:creator)."`
	Keywords      *string `json:"keywords,omitempty" plan:"optional" doc:"The keywords (cp:keywords), one string as read shows it."`
	Description   *string `json:"description,omitempty" plan:"optional" doc:"The description, Visio's Comments (dc:description)."`
	Category      *string `json:"category,omitempty" plan:"optional" doc:"The category (cp:category)."`
	ContentStatus *string `json:"content_status,omitempty" plan:"optional" doc:"The content status (cp:contentStatus)."`
}

// init registers document.set_properties's document-independent rule
// and its help data.
func init() {
	extraRules = append(extraRules, checkSetProperties)
	registerHelp("document.set_properties", setPropertiesRules(), setPropertiesRefuses)
}

// setPropertiesRules are document.set_properties's document-independent
// checks (coreprops.Check's messages): at least one property, and per
// field a value XML can store.
func setPropertiesRules() []string {
	out := []string{"document.set_properties takes at least one property"}
	for _, f := range coreprops.Fields {
		if f.Writable {
			msg, _, _ := coreprops.Check(coreprops.Values{f.Key: "\x01"})
			out = append(out, msg)
		}
	}
	return out
}

// setPropertiesRefuses are document.set_properties's document-dependent
// refusals, one per line.
var setPropertiesRefuses = []string{
	"core properties that cannot be read (not well formed, a root other than cp:coreProperties, two package relationships to core properties, or one to a part the drawing lacks): unreadable_target",
	"a property stored twice or holding elements: unreadable_target at the field",
	"a drawing without core properties whose /docProps/core.xml exists unrelated: operation_failed",
}

// values returns the properties the operation sets, by key.
func (s *DocumentSetPropertiesSpec) values() coreprops.Values {
	return coreprops.Of(s.Title, s.Subject, s.Creator, s.Keywords, s.Description, s.Category, s.ContentStatus)
}

// checkSetProperties is document.set_properties's rule (coreprops.Check):
// at least one property, each holding only characters XML can store.
func checkSetProperties(sp Spec) (string, string, bool) {
	s, ok := sp.(*DocumentSetPropertiesSpec)
	if !ok {
		return "", "", false
	}
	return coreprops.Check(s.values())
}

// DecodePlan implements cli.PlanDecoder for document.set_properties.
func (s *DocumentSetPropertiesSpec) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	var fields []planField
	for _, f := range []struct {
		name string
		dst  **string
	}{{"title", &s.Title}, {"subject", &s.Subject}, {"creator", &s.Creator}, {"keywords", &s.Keywords},
		{"description", &s.Description}, {"category", &s.Category}, {"content_status", &s.ContentStatus}} {
		fields = append(fields, planField{Name: f.name, Decode: func(mv *cli.Value, fp string, dd *cli.Decoder) {
			var str string
			dd.Value(mv, fp, &str)
			*f.dst = &str
		}})
	}
	decodeFields(v, path, d, fields)
}

// Run applies document.set_properties (coreprops.Set): each field given
// is set, adding the core properties part, registered and related from
// the package, when the drawing has none. A value the part already holds
// writes nothing. Refusals are coreprops.Set's: invalid_operation at the
// field for a value XML cannot store or for no field at all,
// unreadable_target when the part cannot be read. It reports no changed
// page or shape.
func (s *DocumentSetPropertiesSpec) Run(ws *edit.Workspace, _ map[string]string, _ string, _ ids.Source) (string, []string, []string, string, error) {
	_, err := coreprops.Set(ws.Package(), ws.Core(), s.values(), func(name string, data []byte, ct, rel string) error {
		if err := ws.AddPart(name, data, ct); err != nil {
			return err
		}
		_, err := ws.AddRel("/", rel, name[1:])
		return err
	})
	return "", nil, nil, "", err
}
