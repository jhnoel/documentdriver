package ops

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/coreprops"
)

// SetProperties is document.set_properties, a contract-only operation
// (docxdriver 0.5.2 has none): the document's core properties.
type SetProperties struct {
	Title         *string `json:"title" doc:"The title (dc:title in docProps/core.xml), as read's properties show it; \"\" writes an empty one."`
	Subject       *string `json:"subject" doc:"The subject (dc:subject)."`
	Creator       *string `json:"creator" doc:"The author (dc:creator)."`
	Keywords      *string `json:"keywords" doc:"The keywords (cp:keywords), one string as read shows it."`
	Description   *string `json:"description" doc:"The description, Word's Comments (dc:description)."`
	Category      *string `json:"category" doc:"The category (cp:category)."`
	ContentStatus *string `json:"content_status" doc:"The content status (cp:contentStatus)."`
}

// opDocumentSetProperties is document.set_properties's entry in the
// operation table.
var opDocumentSetProperties = OpDef{
	Name: "document.set_properties", Oracle: "", New: func() Spec { return &SetProperties{} },
	Rules: []Rule{ruleX("a property value XML can store; at least one property",
		func(o *SetProperties) (string, string, bool) {
			msg, path, bad := coreprops.Check(o.values())
			return msg, path, bad
		}, `{"op":"document.set_properties"}`)},
	Track: Untracked, Direct: Same,
}

// values returns the properties the operation sets, by key.
func (o *SetProperties) values() coreprops.Values {
	return coreprops.Of(o.Title, o.Subject, o.Creator, o.Keywords, o.Description, o.Category, o.ContentStatus)
}

// Run sets the core properties it names (coreprops.Set), adding the core
// properties part, registered and related from the package, when the
// document has none. A value the part already holds writes nothing; a
// part that cannot be read is its unreadable target. Word records no
// revision for a document property, so it is applied directly in both
// change modes, as comments are. It never touches last_modified_by,
// revision or modified.
func (o *SetProperties) Run(env *Env) error {
	_, err := coreprops.Set(env.WS.Package(), env.WS.Core(), o.values(), func(name string, data []byte, ct, rel string) error {
		_, err := env.WS.AddPartFrom("/", rel, ct, name, data)
		return err
	})
	if ce, ok := errors.AsType[*cli.Error](err); ok {
		return &Rejection{Code: ce.Code, Field: ce.Path, Msg: ce.Message, Detail: ce.Detail}
	}
	return err
}
