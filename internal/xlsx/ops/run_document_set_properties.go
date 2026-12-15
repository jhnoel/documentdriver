package ops

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/coreprops"
)

// DocumentSetProperties is document.set_properties: the workbook's core
// properties.
type DocumentSetProperties struct {
	Title         *string `json:"title" doc:"The title (dc:title in docProps/core.xml), as read's properties show it; \"\" writes an empty one."`
	Subject       *string `json:"subject" doc:"The subject (dc:subject)."`
	Creator       *string `json:"creator" doc:"The author (dc:creator)."`
	Keywords      *string `json:"keywords" doc:"The keywords (cp:keywords), one string as read shows it."`
	Description   *string `json:"description" doc:"The description, Excel's Comments (dc:description)."`
	Category      *string `json:"category" doc:"The category (cp:category)."`
	ContentStatus *string `json:"content_status" doc:"The content status (cp:contentStatus)."`
}

// opDocumentSetProperties is document.set_properties's entry in the
// operation table.
var opDocumentSetProperties = OpDef{
	Name: "document.set_properties", New: func() Spec { return &DocumentSetProperties{} },
	Summary: "Sets the workbook's core properties (docProps/core.xml) as read's properties show them: each field given is set (\"\" writes an empty value), a field left out keeps its value, and a value the workbook already has writes nothing. last_modified_by, revision, created and modified are never changed. A workbook with no core properties part gets one.",
	Rules: append([]Rule{
		rule("document.set_properties takes at least one property", "", func(o *DocumentSetProperties) bool { return len(o.values()) == 0 },
			`{"op":"document.set_properties"}`),
	}, storableRules()...),
}

// storableRules are document.set_properties's rules that each property
// holds only characters XML can store, one per field (its path).
func storableRules() []Rule {
	var out []Rule
	for _, f := range coreprops.Fields {
		if !f.Writable {
			continue
		}
		out = append(out, rule(f.Key+" holds only characters XML can store (no control character other than tab, line feed or carriage return)", f.Key,
			func(o *DocumentSetProperties) bool {
				v, ok := o.values()[f.Key]
				_, _, bad := coreprops.Check(coreprops.Values{f.Key: v})
				return ok && bad
			}, `{"op":"document.set_properties","`+f.Key+`":"\u0001"}`))
	}
	return out
}

// values returns the properties the operation sets, by key.
func (o *DocumentSetProperties) values() coreprops.Values {
	return coreprops.Of(o.Title, o.Subject, o.Creator, o.Keywords, o.Description, o.Category, o.ContentStatus)
}

// Run sets the core properties it names (coreprops.Set), adding the
// core properties part, registered and related from the package, when
// the workbook has none. A value the part already holds writes nothing;
// a part that cannot be read is the unreadable target. No value,
// formula or structure changes, so it asks for no recalculation.
func (o *DocumentSetProperties) Run(env *Env) error {
	_, err := coreprops.Set(env.WS.Package(), env.WS.Core(), o.values(), func(name string, data []byte, ct, rel string) error {
		if err := env.WS.AddPart(name, data, ct); err != nil {
			return err
		}
		return coreprops.Relate(env.WS.Package(), env.WS.Core(), rel, name)
	})
	var ce *cli.Error
	if errors.As(err, &ce) {
		r := Refuse(ce.Code, ce.Path, "%s", ce.Message)
		r.Detail = ce.Detail
		return r
	}
	return err
}
