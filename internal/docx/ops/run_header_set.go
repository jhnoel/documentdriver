package ops

// SetHeader is header.set (docxdriver's set_header).
type SetHeader struct {
	At      SectionAddress `json:"at"`
	Kind    *ChromeKind    `json:"kind" default:"null"`
	HTML    string         `json:"html" chars:"xml"`
	Delete  []string       "json:\"delete\" default:\"[]\" doc:\"Addresses of the equations and placeholders of the header that `html` leaves out on purpose, each as read shows it.\""
	Redline *Redline       `json:"redline" default:"null" doc:"How a tracked replacement is marked: auto marks the words that differ, exact strikes the whole old text and inserts the whole new text. Default: the plan's redline, auto without one."`
}

// opHeaderSet is header.set's entry in the operation table.
var opHeaderSet = OpDef{
	Name: "header.set", New: func() Spec { return &SetHeader{} },
	Rules: setHeaderRules, Track: KeepsAdditions, Direct: OwnPath,
	TrackGuards: storySetGuards,
}

// Run sets the section's header of a kind to html's paragraphs (setStory).
func (o *SetHeader) Run(env *Env) error {
	env.useRedline(o.Redline)
	return env.setStory(headerStory, &o.At, o.Kind, o.HTML, o.Delete)
}
