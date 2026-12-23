package ops

import (
	"encoding/json"
	"fmt"
	"io"
	"math"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// Opt is an optional plan field that distinguishes absent from zero: Set
// is true only when the field was written. JSON null is rejected rather
// than read as absent or zero.
type Opt[T any] struct {
	V   T
	Set bool
}

// Some returns a set Opt.
func Some[T any](v T) Opt[T] { return Opt[T]{V: v, Set: true} }

// Slot implements cli.Optional: the place the plan decoder decodes into.
func (o *Opt[T]) Slot() any { return &o.V }

// MarkSet implements cli.Optional.
func (o *Opt[T]) MarkSet() { o.Set = true }

// Plan is a decoded plan: the units of its lengths and its operations in
// order. Every operation names the slide it works on in its address.
type Plan struct {
	// Base is the plan's staleness guard ("" for none): the hash of the
	// deck the plan was written for.
	Base string
	// Units is "pt" (the default) or "emu", as in the views.
	Units string
	Ops   []PlanOp
	// slides are the slides the operations address, set by Compile.
	slides []string
}

// PlanOp is one decoded operation: one of the *Spec types below.
type PlanOp interface{ opName() string }

// OpDef is one entry of the operation table: the name, a constructor of
// its spec (whose struct tags give the plan fields) and its reference
// text. The table drives decoding and `pptx help ops`.
type OpDef struct {
	Name    string
	New     func() PlanOp
	Summary string
	// Pending operations are in the plan grammar but not implemented.
	Pending bool
}

// Ops is the operation table.
var Ops = []OpDef{
	{Name: "object.add", New: func() PlanOp { return &AddSpec{} },
		Summary: "Add a shape, connector or picture to the slide or group `at`, in front. kind is shape, connector or picture. A shape takes geom (a preset) or path (a freeform) and box; a connector takes geom (a connector preset), from and to, first (h or v) for elbow presets, and from_glue and to_glue (\"s12:3\", \"$name:1\" or \"none\"); a picture takes image and box. name is required (\"\" allowed)."},
	{Name: "object.set", New: func() PlanOp { return &SetSpec{} },
		Summary: "Set properties of the object `at`. Every field given is set; every field left out keeps its value. Values take the form `" + cli.Spell("pptx", "read") + "` shows."},
	{Name: "object.move", New: func() PlanOp { return &MoveSpec{} },
		Summary: "Translate the object by dx, dy, applied to the exact stored position."},
	{Name: "object.delete", New: func() PlanOp { return &DeleteSpec{} }, Summary: "Delete the object."},
	{Name: "object.duplicate", New: func() PlanOp { return &DuplicateSpec{} },
		Summary: "Copy the object in front of the original, offset by dx, dy."},
	{Name: "object.reorder", New: func() PlanOp { return &ReorderSpec{} },
		Summary: "Change the paint order: to is front or back, or the address of another object with position before or after."},
	{Name: "text.set", New: func() PlanOp { return &TextSetSpec{} },
		Summary: "Make the object's text body show html (\"\" is one empty paragraph). Paragraphs and runs the html leaves unchanged keep their bytes. at may be a table cell, slide3/s17/row:2/cell:1 (1-based, as read lists the table's cells): only that cell's text changes; a merged-away cell or one without a text body is refused (operation_failed). An equation shows as <opaque data-ref=\"slide3/s17/equation:1\" data-kind=\"equation\"></opaque> and a field (a slide number, a date) as <opaque data-ref=\"slide3/s17/field:1\" data-kind=\"field\" data-text=\"3\"></opaque>: sent back it stays what it is, wherever in the html it stands; one left out must be listed in delete, which deletes it (operation_failed at html otherwise, detail listing those left out); a data-ref or delete entry that names none of the text, or one twice, is not_found. A shape PowerPoint keeps a picture of, for programs that cannot show its equations, takes text edits and keeps the picture as it was (hazard stale-picture), but refuses (operation_failed) an equation's deletion or reordering."},
	{Name: "text.replace", New: func() PlanOp { return &TextReplaceSpec{} },
		Summary: "Replace select (not empty) by with (\"\" deletes) in the object's text, keeping the formatting of the run where each match starts. One match needs nothing more; several need occurrence (1-based) or all. at may be a table cell, slide3/s17/row:2/cell:1."},
	{Name: "group.create", New: func() PlanOp { return &GroupCreateSpec{} },
		Summary: "Group the objects `at` (a list, all in one container). name is required (\"\" allowed)."},
	{Name: "group.ungroup", New: func() PlanOp { return &GroupUngroupSpec{} }, Summary: "Dissolve the group, keeping its children where they are."},
	{Name: "group.fit", New: func() PlanOp { return &GroupFitSpec{} }, Summary: "Fit the group's frame to its children."},
	{Name: "row.insert", New: func() PlanOp { return &RowInsertSpec{} },
		Summary: "Insert count (default 1) empty rows before or after the row at of a table, slide3/s17/row:2 (1-based, as read lists the table's cells). Each new row copies that row's height and every cell's properties (a:tcPr) and paragraph and end-of-paragraph formatting, with no text; spans and merges are not copied, except that rows inserted strictly inside a cell merged down across rows join it (its row_span grows by count). The frame grows by the new rows' height. changed lists the table as read lists it. not_found: a row outside the table, or an object that is not a table. unreadable_target: a table whose cols, rows, cells or frame size read leaves out."},
	{Name: "row.delete", New: func() PlanOp { return &RowDeleteSpec{} },
		Summary: "Delete count (default 1) rows of a table from the row at, slide3/s17/row:2, with their cells and text. A cell merged down across deleted and kept rows loses the deleted ones from its row_span. The frame shrinks by the deleted rows' height. Refused (operation_failed): deleting every row (delete the table instead); deleting the row of a cell merged down past the rows deleted (its text would have no cell; delete those rows too, or the others first). not_found: rows outside the table. unreadable_target as row.insert."},
	{Name: "column.insert", New: func() PlanOp { return &ColumnInsertSpec{} },
		Summary: "Insert count (default 1) empty grid columns before or after the column at of a table, slide3/s17/column:2 (1-based; cell:C of a row is column C). Each new column copies that column's width and, in every row, its cell's properties and paragraph formatting, with no text; columns inserted strictly inside a cell merged across columns join it (its column_span grows by count). The other columns keep their widths and the frame grows by the new columns' width. changed lists the table. not_found and unreadable_target as row.insert."},
	{Name: "column.delete", New: func() PlanOp { return &ColumnDeleteSpec{} },
		Summary: "Delete count (default 1) grid columns of a table from the column at, slide3/s17/column:2, with their cells and text. A cell merged across deleted and kept columns loses the deleted ones from its column_span. The other columns keep their widths and the frame shrinks by the deleted columns' width. Refused (operation_failed): deleting every column; deleting the column of a cell merged across past the columns deleted. not_found: columns outside the table. unreadable_target as row.insert."},
	{Name: "slide.add", New: func() PlanOp { return &SlideAddSpec{} },
		Summary: "Add a new slide made from the slide layout `layout` (slideLayout2, as read lists the deck's layouts), slideN with the next free N, at the end of the deck and in its last section, or immediately before or after the slide to (with position) in to's section. The slide holds the layout's placeholders, empty, in the layout's order with ids s2, s3, ... (read lists them as the layout's placeholders), and no date, footer or slide number placeholder; they take their position and formatting from the layout. changed lists the slide as read lists it; with as, a later operation reaches it as $name ($name/s2 for its first placeholder) and aliases gives its address, slideN. not_found at layout: a layout read does not list. Refused (operation_failed): no slide id left below 2147483648; at to: a to the sections do not list exactly once. unreadable_target at layout: the layout cannot be read."},
	{Name: "slide.delete", New: func() PlanOp { return &SlideDeleteSpec{} },
		Summary: "Delete the slide `at` (slide3) with what only it holds: its notes slide, comments, tags, charts and media no other part refers to; layouts, masters, the notes master, comment authors and shared media stay. The slide leaves the slide list, the custom shows, its section (a section left empty stays) and the list of slides folded in outline view; its address is in deleted, and a later operation that names it, or an alias on it, is not_found. Refused (operation_failed at at): the only slide; a slide another part links to (a hyperlink, action or zoom that jumps to it; a relationship to it that nothing uses any more, left by object.delete, is removed instead); a slide the presentation names from anything but its slide list and custom shows; a deck with a relationships part that cannot be read. unreadable_target when the slide's own relationships cannot be read."},
	{Name: "slide.reorder", New: func() PlanOp { return &SlideReorderSpec{} },
		Summary: "Move the slide `at` immediately before or after the slide to. With sections it joins to's section, beside it; a section left empty stays. Slide addresses are part names, so no address changes; only the index read lists does. A move that leaves the order as it is writes nothing. Refused (operation_failed): to equal to at (at to); a slide the sections do not list exactly once, or the slide list names more than once."},
	{Name: "slide.duplicate", New: func() PlanOp { return &SlideDuplicateSpec{} },
		Summary: "Copy the slide `at` to a new slide, slideN with the next free N, placed right after it in its section, or immediately before or after the slide to (with position) in to's section. The copy shares the layout and media and gets its own copy of every other part only the slide holds: its notes slide (pointing at the copy), comments (renumbered, the comment authors' lastIdx raised), tags, charts with their embedded workbooks, embedded objects and diagrams. Object ids stay; each a16:creationId and the slide's p14:creationId are new. Links and actions on the copy that jump to a slide, the slide itself included, still jump there; custom shows do not list the copy. changed lists the copy as read lists it; with as, a later operation reaches it as $name ($name/s2 for its object s2) and aliases gives its address, slideN. Refused (operation_failed at at): a slide with modern comments; comments whose author the comment authors do not list, or no comment authors; no slide id left below 2147483648; a deck with a relationships part that cannot be read; at to: a to the sections do not list exactly once. unreadable_target when the slide, its relationships or an XML part it holds (its notes slide, ...) cannot be read."},
	{Name: "slide.set_speaker_notes", New: func() PlanOp { return &SlideSetSpeakerNotesSpec{} },
		Summary: "Make the speaker notes of the slide `at` show html, in text.set's grammar (\"\" is one empty paragraph): the text of its notes slide's body placeholder, which read lists as the slide's speaker_notes. Writing read's value back writes nothing. A slide without a notes slide gets one (slide image and notes placeholders, as PowerPoint makes them) from the deck's notes master; \"\" on such a slide writes nothing. changed lists the slide as read lists it. Refused (operation_failed at at): a deck without a notes master (none is invented), a notes master without a body placeholder or that cannot be read, a strict deck needing a new notes slide, a notes slide with no body placeholder or several, a slide with several notes slides or a missing one. unreadable_target when the slide's relationships or its notes slide cannot be read."},
	{Name: "document.set_properties", New: func() PlanOp { return &DocumentSetPropertiesSpec{} },
		Summary: "Set the deck's core properties (docProps/core.xml) as read's properties show them; there is no at. Each field given is set (\"\" writes an empty value), a field left out keeps its value, and a value the deck already has writes nothing. At least one field; a value with a control character other than tab, line feed or carriage return is invalid_operation at the field. last_modified_by, revision, created and modified are never changed. A deck with no core properties gets /docProps/core.xml, its content type and a package relationship. changed is empty; parts lists what was written. unreadable_target: core properties that cannot be read (not well formed, a root other than cp:coreProperties, two package relationships to core properties, or one to a part the deck lacks); at the field: a property stored twice or holding elements. operation_failed: a deck without core properties whose /docProps/core.xml exists unrelated."},
	{Name: "xml.set", New: func() PlanOp { return &XMLSetSpec{} }, Pending: true},
}

// LookupOp returns the table entry named name.
func LookupOp(name string) (*OpDef, bool) {
	for i := range Ops {
		if Ops[i].Name == name {
			return &Ops[i], true
		}
	}
	return nil, false
}

// OpNames returns the names of the operations, in the table's order.
func OpNames() []string { return cli.OpNames(Ops, func(d *OpDef) string { return d.Name }) }

// DecodePlan reads a plan (ParsePlan).
func DecodePlan(r io.Reader) (*Plan, error) {
	b, err := io.ReadAll(r)
	if err != nil {
		return nil, cli.Errorf(cli.CodeIO, "", "read the plan: %v", err)
	}
	return ParsePlan(b)
}

// ParsePlan decodes a plan's text with the shared plan decoder
// (internal/cli): unknown fields anywhere, unknown operations, null
// values and duplicate keys are errors, each with the path of the value
// it is about. The error is a cli.Errors holding every fault found.
func ParsePlan(text []byte) (*Plan, error) {
	env, d := cli.ParsePlan(text, "units")
	if env == nil {
		return nil, d.Err()
	}
	p := &Plan{Units: "pt", Base: env.Base}
	if u := env.Settings["units"]; u != nil {
		d.Value(u, "units", &p.Units)
		if u.Kind == cli.String && p.Units != "pt" && p.Units != "emu" {
			d.Fail(cli.CodeInvalidPlan, "units", u, "units is pt or emu, not %q", p.Units)
		}
	}
	for i, op := range env.Ops {
		if env.Names[i] == "" {
			continue
		}
		def, ok := LookupOp(env.Names[i])
		if !ok {
			d.UnknownOp(i, op, "pptx", OpNames())
			continue
		}
		spec := def.New()
		d.Struct(op, cli.Index("ops", i), spec, "op")
		p.Ops = append(p.Ops, spec)
	}
	if err := d.Err(); err != nil {
		return nil, err
	}
	return p, nil
}

// Transform holds the transform fields of object.add and object.set, in
// slide space and the plan's units: box [x, y, w, h], rotation in
// degrees, flips.
type Transform struct {
	Box   Opt[[4]float64] `json:"box"`
	Rot   Opt[float64]    `json:"rot" doc:"Degrees clockwise; any number, stored modulo 360 as read shows it (-90 is 270)."`
	FlipH Opt[bool]       `json:"flip_h"`
	FlipV Opt[bool]       `json:"flip_v"`
}

// ColorSpec is a colour in the views' form: {"scheme": "accent1"} or
// {"hex": "#FF0000"}, optionally with modifiers ("mods": [{"lumMod":
// 75000}, "inv"]); {"rgb": "FF0000", "mods": [...]} for an sRGB colour
// with modifiers; {"sys": ...} and {"preset": ...} as read. A "hex" next
// to a reference is the displayed value the views derive: it may be given
// back, and must then match. Type is a non-solid line fill shown as
// {"type": "gradFill"}, writable only unchanged.
type ColorSpec struct {
	Scheme Opt[string]            `json:"scheme"`
	RGB    Opt[string]            `json:"rgb"`
	Sys    Opt[string]            `json:"sys"`
	Preset Opt[string]            `json:"preset"`
	HSL    Opt[[3]int64]          `json:"hsl"`
	ScRGB  Opt[[3]int64]          `json:"scrgb"`
	Mods   Opt[[]json.RawMessage] `json:"mods"`
	Hex    Opt[string]            `json:"hex" short:"#"`
	Type   Opt[string]            `json:"type"`
	// XML is the raw fill element read --detail full shows beside type:
	// sent back, it must be the fill the object holds.
	XML Opt[string] `json:"xml"`
}

// FillSpec is a fill in the views' form: "none", a colour (a solid fill),
// or {"type": "gradFill"} for a fill shown as raw XML, writable only
// unchanged.
type FillSpec struct {
	None  bool
	Color *ColorSpec
}

// DecodePlan implements cli.PlanDecoder: "none" or a colour object, with
// the path of any fault inside it.
func (f *FillSpec) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	if v.Kind == cli.String {
		if v.Str != "none" {
			err := cli.Errorf(cli.CodeInvalidPlan, path, "fill %q: want \"none\" or a colour", v.Str)
			if hex, ok := strings.CutPrefix(v.Str, "#"); ok && validHex(strings.ToUpper(hex)) {
				err.Hint = `write {"hex":"` + v.Str + `"}`
			}
			d.Add(err, v)
			return
		}
		f.None = true
		return
	}
	f.Color = &ColorSpec{}
	d.Struct(v, path, f.Color)
}

// LineSpec is an outline in the views' form: "none", or the properties to
// set: w in the plan's units, color, dash and cap as DrawingML names them,
// head and tail as "triangle" or "triangle w=sm len=lg". Properties left
// out keep the value shown.
type LineSpec struct {
	None  bool
	W     Opt[float64]
	Color *ColorSpec
	Dash  Opt[string]
	Cap   Opt[string]
	Head  Opt[string]
	Tail  Opt[string]
}

// DecodePlan implements cli.PlanDecoder: "none" or an object of the
// properties to set, with the path of any fault inside it.
func (l *LineSpec) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	if v.Kind == cli.String {
		if v.Str != "none" {
			err := cli.Errorf(cli.CodeInvalidPlan, path, "line %q: want \"none\" or an object", v.Str)
			if hex, ok := strings.CutPrefix(v.Str, "#"); ok && validHex(strings.ToUpper(hex)) {
				err.Hint = `write {"color":{"hex":"` + v.Str + `"}}`
			}
			d.Add(err, v)
			return
		}
		l.None = true
		return
	}
	var w struct {
		W     Opt[float64] `json:"w"`
		Color *ColorSpec   `json:"color"`
		Dash  Opt[string]  `json:"dash"`
		Cap   Opt[string]  `json:"cap"`
		Head  Opt[string]  `json:"head"`
		Tail  Opt[string]  `json:"tail"`
	}
	d.Struct(v, path, &w)
	*l = LineSpec{W: w.W, Color: w.Color, Dash: w.Dash, Cap: w.Cap, Head: w.Head, Tail: w.Tail}
}

// InsetsSpec is a text body's insets in the plan's units: Sides are
// left, top, right, bottom (lIns, tIns, rIns, bIns), each set only when
// the plan gives it. The wire form is the array [left, top, right,
// bottom] that --detail full shows (all four; not CSS order), or the
// object {"left", "top", "right", "bottom"} with any non-empty subset,
// the sides left out keeping the value shown.
type InsetsSpec struct {
	Sides [4]Opt[float64]
}

// HelpType implements cli.HelpTyper.
func (*InsetsSpec) HelpType() string { return "[left, top, right, bottom] or object" }

// DecodePlan implements cli.PlanDecoder.
func (s *InsetsSpec) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	if v.Kind == cli.Array {
		var a [4]float64
		d.Value(v, path, &a)
		for i := range a {
			s.Sides[i] = Some(a[i])
		}
		return
	}
	if v.Kind != cli.Object {
		d.Fail(cli.CodeInvalidPlan, path, v, "insets: want [left, top, right, bottom] (not CSS order) or an object of left, top, right, bottom, found %s", v.Kind)
		return
	}
	var w struct {
		Left   Opt[float64] `json:"left"`
		Top    Opt[float64] `json:"top"`
		Right  Opt[float64] `json:"right"`
		Bottom Opt[float64] `json:"bottom"`
	}
	d.Struct(v, path, &w)
	s.Sides = [4]Opt[float64]{w.Left, w.Top, w.Right, w.Bottom}
	if !w.Left.Set && !w.Top.Set && !w.Right.Set && !w.Bottom.Set && len(v.Members) == 0 {
		d.Fail(cli.CodeInvalidPlan, path, v, "insets: give at least one of left, top, right, bottom")
	}
}

// BodySpec is a shape's text body properties in the views' form (`text`
// in --detail full): anchor, wrap, vert, vertOverflow and horzOverflow as
// DrawingML names them, insets [left, top, right, bottom] (not CSS
// order; see InsetsSpec) and spcCol in
// the plan's units, rot in degrees, numCol a count, the flags as
// booleans, autofit "none", "shape" (a:spAutoFit) or "shrink"
// (a:normAutofit) with fontScale and lnSpcReduction in percent.
// Properties left out keep the value shown.
type BodySpec struct {
	Anchor           Opt[string]  `json:"anchor"`
	Wrap             Opt[string]  `json:"wrap"`
	Insets           *InsetsSpec  `json:"insets" doc:"[left, top, right, bottom], not CSS order; or {\"left\",\"top\",\"right\",\"bottom\"}, any subset, the rest keep their shown values."`
	Autofit          Opt[string]  `json:"autofit"`
	FontScale        Opt[float64] `json:"font_scale"`
	LnSpcReduction   Opt[float64] `json:"ln_spc_reduction"`
	Vert             Opt[string]  `json:"vert"`
	Rot              Opt[float64] `json:"rot"`
	NumCol           Opt[int64]   `json:"num_col"`
	SpcCol           Opt[float64] `json:"spc_col"`
	RtlCol           Opt[bool]    `json:"rtl_col"`
	AnchorCtr        Opt[bool]    `json:"anchor_ctr"`
	Upright          Opt[bool]    `json:"upright"`
	VertOverflow     Opt[string]  `json:"vert_overflow"`
	HorzOverflow     Opt[string]  `json:"horz_overflow"`
	CompatLnSpc      Opt[bool]    `json:"compat_ln_spc"`
	SpcFirstLastPara Opt[bool]    `json:"spc_first_last_para"`
	FromWordArt      Opt[bool]    `json:"from_word_art"`
	ForceAA          Opt[bool]    `json:"force_aa"`
}

// attrs returns the stored a:bodyPr attribute values the spec gives,
// in derive.BodyAttrs order (the insets and lengths rounded to whole EMU
// in units u), and the stored autofit scales. Values are checked by the
// caller against the schema.
func (b BodySpec) attrs(u interface{ ToEMU(float64) float64 }) (map[string]string, error) {
	out := map[string]string{}
	str := func(k string, v Opt[string]) {
		if v.Set {
			out[k] = v.V
		}
	}
	flag := func(k string, v Opt[bool]) {
		if v.Set {
			out[k] = map[bool]string{true: "1", false: "0"}[v.V]
		}
	}
	str("anchor", b.Anchor)
	str("wrap", b.Wrap)
	if b.Insets != nil {
		for i, k := range []string{"lIns", "tIns", "rIns", "bIns"} {
			if v := b.Insets.Sides[i]; v.Set {
				out[k] = emuString(u.ToEMU(v.V))
			}
		}
	}
	str("vert", b.Vert)
	if b.Rot.Set {
		x := math.Round(b.Rot.V * 60000)
		if math.Abs(x) > math.MaxInt32 {
			return nil, fmt.Errorf("text rot %v: out of range", b.Rot.V)
		}
		out["rot"] = strconv.FormatInt(int64(x), 10)
	}
	if b.NumCol.Set {
		out["numCol"] = strconv.FormatInt(b.NumCol.V, 10)
	}
	if b.SpcCol.Set {
		out["spcCol"] = emuString(u.ToEMU(b.SpcCol.V))
	}
	flag("rtlCol", b.RtlCol)
	flag("anchorCtr", b.AnchorCtr)
	flag("upright", b.Upright)
	str("vertOverflow", b.VertOverflow)
	str("horzOverflow", b.HorzOverflow)
	flag("compatLnSpc", b.CompatLnSpc)
	flag("spcFirstLastPara", b.SpcFirstLastPara)
	flag("fromWordArt", b.FromWordArt)
	flag("forceAA", b.ForceAA)
	for _, s := range []struct {
		k string
		v Opt[float64]
	}{{"fontScale", b.FontScale}, {"lnSpcReduction", b.LnSpcReduction}} {
		if s.v.Set {
			x := math.Round(s.v.V * 1000)
			if math.Abs(x) > math.MaxInt32 {
				return nil, fmt.Errorf("text %s %v: out of range", s.k, s.v.V)
			}
			out[s.k] = strconv.FormatInt(int64(x), 10)
		}
	}
	return out, nil
}

// emuString rounds an EMU length to whole EMU, out of range values
// becoming a string the schema check refuses.
func emuString(x float64) string {
	if x > math.MaxInt64/2 || x < math.MinInt64/2 {
		return strconv.FormatFloat(x, 'g', -1, 64)
	}
	return strconv.FormatInt(int64(math.Round(x)), 10)
}

// AddSpec is object.add.
type AddSpec struct {
	// At is the slide ("slide3") or group ("slide3/s40", "$name") to add
	// into, in front.
	At    string        `json:"at"`
	Alias Opt[string]   `json:"as"`
	Kind  string        `json:"kind" enum:"shape,connector,picture"`
	Name  Opt[string]   `json:"name" plan:"needed" doc:"Every object has a name; \"\" is allowed."`
	Geom  Opt[string]   `json:"geom"`
	Path  Opt[PathSpec] `json:"path"`
	Transform
	Custom Opt[CustomSpec]     `json:"custom"`
	Parent Opt[string]         `json:"-"` // the group to add into, from At (Compile)
	Fill   Opt[FillSpec]       `json:"fill"`
	Line   Opt[LineSpec]       `json:"line"`
	HTML   Opt[string]         `json:"html"`
	Text   Opt[BodySpec]       `json:"text"`
	Start  Opt[string]         `json:"from_glue"` // glue: "s12:3" or "$name:1"
	End    Opt[string]         `json:"to_glue"`
	From   Opt[[2]float64]     `json:"from"`
	To     Opt[[2]float64]     `json:"to"`
	First  Opt[string]         `json:"first"`
	Adj    Opt[map[string]any] `json:"adj"`
	PictureFields
	NonVisual
}

// NonVisual holds the non-visual properties of object.add and object.set
// in the views' form: descr (alternative text) and title as strings (""
// removes them), hidden as a boolean, and txBox (a shape that is
// PowerPoint's text box) as a boolean.
type NonVisual struct {
	Descr  Opt[string] `json:"descr"`
	Title  Opt[string] `json:"title"`
	Hidden Opt[bool]   `json:"hidden"`
	TxBox  Opt[bool]   `json:"tx_box"`
}

// PictureFields are a picture's fields on object.add and object.set, in
// the views' form. image is the image part as shown (a part of the deck)
// or a local PNG, JPEG or GIF file; svg likewise for an SVG file, whose
// raster fallback is image, or "none"; crop and fillRect are [l, t, r, b]
// in percent; fit is stretch (or tile, writable back unchanged only);
// locks sets the a:picLocks flags given, true or false, keeping the
// others.
type PictureFields struct {
	Image    Opt[string]          `json:"image"`
	SVG      Opt[string]          `json:"svg"`
	Crop     Opt[[4]float64]      `json:"crop"`
	Fit      Opt[string]          `json:"fit"`
	FillRect Opt[[4]float64]      `json:"fill_rect"`
	Locks    Opt[map[string]bool] `json:"locks"`
}

// any reports whether any picture field is given.
func (p PictureFields) any() bool {
	return p.Image.Set || p.SVG.Set || p.Crop.Set || p.Fit.Set || p.FillRect.Set || p.Locks.Set
}

// SetSpec is object.set: every written field is set, every absent field
// is left as it is. Fields take the form the views show them in.
type SetSpec struct {
	Target string      `json:"at"`
	Name   Opt[string] `json:"name"`
	Transform
	Geom   Opt[string]         `json:"geom"`
	Adj    Opt[map[string]any] `json:"adj"`
	Path   Opt[PathSpec]       `json:"path"`
	Custom Opt[CustomSpec]     `json:"custom"`
	Fill   Opt[FillSpec]       `json:"fill"`
	Line   Opt[LineSpec]       `json:"line"`
	HTML   Opt[string]         `json:"html"`
	Text   Opt[BodySpec]       `json:"text"`
	Start  Opt[string]         `json:"from_glue"`
	End    Opt[string]         `json:"to_glue"`
	From   Opt[[2]float64]     `json:"from"`
	To     Opt[[2]float64]     `json:"to"`
	First  Opt[string]         `json:"first"`
	Elbows Opt[[][2]float64]   `json:"elbows"`
	PictureFields
	NonVisual
}

// MoveSpec is object.move: translate by dx, dy applied to the exact
// stored EMU.
type MoveSpec struct {
	Target string       `json:"at"`
	DX     Opt[float64] `json:"dx" doc:"In the plan's units; with units emu a whole number. At most what a coordinate holds (a:ST_Coordinate)."`
	DY     Opt[float64] `json:"dy" doc:"As dx."`
}

// DeleteSpec is object.delete.
type DeleteSpec struct {
	Target string `json:"at"`
}

// DuplicateSpec is object.duplicate.
type DuplicateSpec struct {
	Target string       `json:"at"`
	Alias  Opt[string]  `json:"as"`
	DX     Opt[float64] `json:"dx" doc:"As object.move's dx."`
	DY     Opt[float64] `json:"dy" doc:"As object.move's dy."`
}

// ReorderSpec is object.reorder: to is front or back, or the address of
// another object with position before or after.
type ReorderSpec struct {
	Target string      `json:"at"`
	To     string      `json:"to" doc:"front, back, or the address of another object on the slide."`
	Pos    Opt[string] `json:"position" enum:"before,after" doc:"Required when to is an address."`
	Ref    Opt[string] `json:"-"` // the object To addresses, from To (Compile)
}

// GroupCreateSpec is group.create.
type GroupCreateSpec struct {
	Targets []string    `json:"at"`
	Alias   Opt[string] `json:"as"`
	Name    Opt[string] `json:"name" plan:"needed"`
}

// GroupUngroupSpec is group.ungroup.
type GroupUngroupSpec struct {
	Target string `json:"at"`
}

// GroupFitSpec is group.fit.
type GroupFitSpec struct {
	Target string `json:"at"`
}

// TextSetSpec is text.set: the object's text body becomes html, in the
// grammar the read view emits (internal/pptx/ops/text). "" is a body with one
// empty paragraph; the field itself is required. Delete lists the
// equations and fields html leaves out.
type TextSetSpec struct {
	Target string        `json:"at"`
	HTML   Opt[string]   `json:"html" plan:"needed"`
	Delete Opt[[]string] `json:"delete" doc:"Addresses of equations and fields (slide3/s17/equation:1, slide3/s17/field:1, as read shows them in data-ref; $name/equation:1 for an object an earlier op made with as) that html leaves out: they are deleted. One html leaves out and delete does not list is refused."`
}

// TextReplaceSpec is text.replace: select (non-empty) replaced by with
// ("" deletes), in the run where each match starts. More than one match
// needs occurrence (1-based) or all.
type TextReplaceSpec struct {
	Target string      `json:"at"`
	Find   Opt[string] `json:"select" plan:"needed" doc:"Exact text, not empty."`
	With   Opt[string] `json:"with" plan:"needed" doc:"Plain text; \"\" deletes, \\n is a line break."`
	All    Opt[bool]   `json:"all" doc:"Replace every match. Not with occurrence."`
	Occ    Opt[int]    `json:"occurrence" doc:"Which match, counting from 1."`
}

// SlideAddSpec is slide.add: a new slide made from the layout, at the
// end of the deck or before or after the slide to.
type SlideAddSpec struct {
	Layout string      `json:"layout" doc:"A slide layout as read lists it, such as slideLayout2."`
	Alias  Opt[string] `json:"as" doc:"An alias for the new slide: $name names it in later operations, as a slide and as the first segment of an object address ($name/s2)."`
	To     Opt[string] `json:"to" doc:"A slide to place the new slide beside, such as slide1; with position."`
	Pos    Opt[string] `json:"position" enum:"before,after" doc:"before or after to; only with to."`
}

// SlideDeleteSpec is slide.delete: at is the slide to delete.
type SlideDeleteSpec struct {
	At string `json:"at" doc:"A slide, such as slide3."`
}

// SlideReorderSpec is slide.reorder: the slide at moves immediately
// before or after the slide to.
type SlideReorderSpec struct {
	At  string      `json:"at" doc:"A slide, such as slide3."`
	To  string      `json:"to" doc:"Another slide, such as slide1."`
	Pos Opt[string] `json:"position" plan:"needed" enum:"before,after"`
}

// SlideDuplicateSpec is slide.duplicate: the slide at is copied to a
// new slide, right after it, or before or after the slide to.
type SlideDuplicateSpec struct {
	At    string      `json:"at" doc:"A slide, such as slide3."`
	Alias Opt[string] `json:"as" doc:"An alias for the copy: $name names it in later operations, as a slide and as the first segment of an object address ($name/s2)."`
	To    Opt[string] `json:"to" doc:"Another slide to place the copy beside, such as slide1; with position."`
	Pos   Opt[string] `json:"position" enum:"before,after" doc:"before or after to; only with to."`
}

// SlideSetSpeakerNotesSpec is slide.set_speaker_notes: the speaker notes of the slide
// at become html, in text.set's grammar.
type SlideSetSpeakerNotesSpec struct {
	At   string      `json:"at" doc:"A slide, such as slide3."`
	HTML Opt[string] `json:"html" plan:"needed" doc:"The notes in text.set's grammar; \"\" is one empty paragraph."`
}

// XMLSetSpec is xml.set.
type XMLSetSpec struct {
	Target string `json:"at"`
	XML    string `json:"xml"`
}

// opName returns "object.add" for an AddSpec operation.
func (*AddSpec) opName() string { return "object.add" }

// opName returns "object.set" for a SetSpec operation.
func (*SetSpec) opName() string { return "object.set" }

// opName returns "object.move" for a MoveSpec operation.
func (*MoveSpec) opName() string { return "object.move" }

// opName returns "object.delete" for a DeleteSpec operation.
func (*DeleteSpec) opName() string { return "object.delete" }

// opName returns "object.duplicate" for a DuplicateSpec operation.
func (*DuplicateSpec) opName() string { return "object.duplicate" }

// opName returns "object.reorder" for a ReorderSpec operation.
func (*ReorderSpec) opName() string { return "object.reorder" }

// opName returns "group.create" for a GroupCreateSpec operation.
func (*GroupCreateSpec) opName() string { return "group.create" }

// opName returns "group.ungroup" for a GroupUngroupSpec operation.
func (*GroupUngroupSpec) opName() string { return "group.ungroup" }

// opName returns "group.fit" for a GroupFitSpec operation.
func (*GroupFitSpec) opName() string { return "group.fit" }

// opName returns "text.set" for a TextSetSpec operation.
func (*TextSetSpec) opName() string { return "text.set" }

// opName returns "text.replace" for a TextReplaceSpec operation.
func (*TextReplaceSpec) opName() string { return "text.replace" }

// opName returns "slide.add" for a SlideAddSpec operation.
func (*SlideAddSpec) opName() string { return "slide.add" }

// opName returns "slide.delete" for a SlideDeleteSpec operation.
func (*SlideDeleteSpec) opName() string { return "slide.delete" }

// opName returns "slide.reorder" for a SlideReorderSpec operation.
func (*SlideReorderSpec) opName() string { return "slide.reorder" }

// opName returns "slide.duplicate" for a SlideDuplicateSpec operation.
func (*SlideDuplicateSpec) opName() string { return "slide.duplicate" }

// opName returns "slide.set_speaker_notes" for a SlideSetSpeakerNotesSpec operation.
func (*SlideSetSpeakerNotesSpec) opName() string { return "slide.set_speaker_notes" }

// opName returns "xml.set" for an XMLSetSpec operation.
func (*XMLSetSpec) opName() string { return "xml.set" }
