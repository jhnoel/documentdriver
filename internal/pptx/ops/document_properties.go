package ops

import (
	"github.com/jhnoel/documentdriver/internal/ooxml/coreprops"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// DocumentSetPropertiesSpec is document.set_properties: the deck's core
// properties (docProps/core.xml), as read's properties show them. It
// takes no at: a package has one set of core properties.
type DocumentSetPropertiesSpec struct {
	Title         Opt[string] `json:"title" doc:"The title (dc:title in docProps/core.xml), as read's properties show it; \"\" writes an empty one."`
	Subject       Opt[string] `json:"subject" doc:"The subject (dc:subject)."`
	Creator       Opt[string] `json:"creator" doc:"The author (dc:creator)."`
	Keywords      Opt[string] `json:"keywords" doc:"The keywords (cp:keywords), one string as read shows it."`
	Description   Opt[string] `json:"description" doc:"The description, PowerPoint's Comments (dc:description)."`
	Category      Opt[string] `json:"category" doc:"The category (cp:category)."`
	ContentStatus Opt[string] `json:"content_status" doc:"The content status (cp:contentStatus)."`
}

// opName returns "document.set_properties" for a
// DocumentSetPropertiesSpec operation.
func (*DocumentSetPropertiesSpec) opName() string { return "document.set_properties" }

// values returns the properties the spec sets, by key (coreprops.Of):
// the fields the plan gives.
func (s *DocumentSetPropertiesSpec) values() coreprops.Values {
	ptr := func(o Opt[string]) *string {
		if !o.Set {
			return nil
		}
		return &o.V
	}
	return coreprops.Of(ptr(s.Title), ptr(s.Subject), ptr(s.Creator), ptr(s.Keywords), ptr(s.Description), ptr(s.Category), ptr(s.ContentStatus))
}

// DocumentSetProperties is document.set_properties: each value is set
// in the core properties part (coreprops.Set), which is added, with its
// content type Override and package relationship, when the deck has
// none. A value the part already holds writes nothing.
type DocumentSetProperties struct {
	Values coreprops.Values
}

// Name implements Op.
func (*DocumentSetProperties) Name() string { return "document.set_properties" }

// apply sets the values through the edit core. A new part is added
// inside the transaction as the other part writers of this package add
// theirs: the content types stream, the part and the package
// relationships are each declared. Refusals are coreprops.Set's
// *cli.Error (unreadable_target, operation_failed), at the field where
// one property is at fault; the edit result reports them at the
// operation.
func (o *DocumentSetProperties) apply(t *Tx) error {
	cw := t.ws.Core()
	_, err := coreprops.Set(t.pkg, cw, o.Values, func(name string, data []byte, ct, rel string) error {
		t.ws.DeclarePart(opc.ContentTypesName)
		if _, err := t.pkg.AddPart(name, data, ct); err != nil {
			return err
		}
		t.ws.DeclarePart(name)
		return coreprops.Relate(t.pkg, cw, rel, name)
	})
	return err
}
