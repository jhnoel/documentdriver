package ops

// SetFooter is footer.set (docxdriver's set_footer).
type SetFooter struct {
	At      SectionAddress `json:"at"`
	Kind    *ChromeKind    `json:"kind" default:"null"`
	HTML    string         `json:"html" chars:"xml"`
	Delete  []string       "json:\"delete\" default:\"[]\" doc:\"Addresses of the equations and placeholders of the footer that `html` leaves out on purpose, each as read shows it.\""
	Redline *Redline       `json:"redline" default:"null" doc:"How a tracked replacement is marked: auto marks the words that differ, exact strikes the whole old text and inserts the whole new text. Default: the plan's redline, auto without one."`
}

// opFooterSet is footer.set's entry in the operation table.
var opFooterSet = OpDef{
	Name: "footer.set", New: func() Spec { return &SetFooter{} },
	Rules: setFooterRules, Track: ComplexField, Direct: OwnPath,
	TrackGuards: storySetGuards,
}

// Run sets the section's footer of a kind to html's paragraphs (setStory).
func (o *SetFooter) Run(env *Env) error {
	env.useRedline(o.Redline)
	return env.setStory(footerStory, &o.At, o.Kind, o.HTML, o.Delete)
}
