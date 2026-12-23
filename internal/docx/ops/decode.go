package ops

import (
	"encoding/hex"
	"fmt"
	"math"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/model"
)

// Plan fields are decoded by the shared decoder (internal/cli): it
// carries the path of every value, refuses unknown fields, missing
// required ones and null, and reports every fault it finds. The types
// below with a wire form of their own implement cli.PlanDecoder; every
// fault is an invalid_plan error at the value's path, except a string
// that is not an address in the contract's grammar, an invalid_operation
// there (badAddress), as in the other tools, and a length out of its
// field's range or precision (badValue).

// bad records an invalid_plan fault about v at path.
func bad(d *cli.Decoder, v *cli.Value, path, format string, args ...any) {
	d.Fail(cli.CodeInvalidPlan, path, v, format, args...)
}

// badValue records an invalid_operation fault about v at path: a
// number of the right type that the field does not take (out of range,
// finer than the field stores), a rule a value breaks rather than the
// plan's shape (docs/contract.md section 2), still found with the plan.
func badValue(d *cli.Decoder, v *cli.Value, path, format string, args ...any) {
	d.Fail(cli.CodeInvalidOperation, path, v, format, args...)
}

// planString returns v's string, or records a fault.
func planString(d *cli.Decoder, v *cli.Value, path string) (string, bool) {
	if v.Kind != cli.String {
		bad(d, v, path, "expected a string, found %s", v.Kind)
		return "", false
	}
	return v.Str, true
}

// planNumber returns v's number, or records a fault.
func planNumber(d *cli.Decoder, v *cli.Value, path string) (float64, bool) {
	if v.Kind != cli.Number {
		bad(d, v, path, "expected a number, found %s", v.Kind)
		return 0, false
	}
	f, err := strconv.ParseFloat(v.Num, 64)
	if err != nil || math.IsInf(f, 0) {
		badValue(d, v, path, "the number %s is out of range", v.Num)
		return 0, false
	}
	return f, true
}

// DecodePlan implements cli.PlanDecoder: a number that is not whole is
// the wrong shape; a negative one, or one too large to be exact, is a
// value the field does not take. 1.0 is the number 1.
func (w *Whole) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	f, ok := planNumber(d, v, path)
	if !ok {
		return
	}
	switch {
	case f != math.Trunc(f):
		bad(d, v, path, "expected a whole number, found %s", v.Num)
	case f < 0:
		badValue(d, v, path, "expected a whole number from 0, found %s", v.Num)
	case f > maxWhole:
		badValue(d, v, path, "the whole number %s is past %d, the largest a plan states exactly", v.Num, int64(maxWhole))
	default:
		*w = Whole(f)
	}
}

// decodeSpec decodes an operation object into its Spec; the "op" member
// is the operation's name, not a field. It reports whether it decoded
// without a fault.
func decodeSpec(d *cli.Decoder, v *cli.Value, path string, spec Spec) bool {
	n := len(d.Errs())
	d.Struct(v, path, spec, "op")
	return len(d.Errs()) == n
}

// DecodePlan implements cli.PlanDecoder.
func (p *Points) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	f, ok := planNumber(d, v, path)
	if !ok {
		return
	}
	if f < 0 {
		badValue(d, v, path, "expected a length from 0 points, found %s", v.Num)
		return
	}
	n, msg := pointsFrom(f)
	if msg != "" {
		badValue(d, v, path, "%s", msg)
		return
	}
	*p = Points(n)
}

// DecodePlan implements cli.PlanDecoder.
func (p *SignedPoints) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	f, ok := planNumber(d, v, path)
	if !ok {
		return
	}
	n, msg := pointsFrom(f)
	if msg != "" {
		badValue(d, v, path, "%s", msg)
		return
	}
	*p = SignedPoints(n)
}

// paragraphForm is what a paragraph address is, for the message that
// refuses one.
const paragraphForm = "a paragraph address is the paragraph's id as read shows it, eight upper-case hexadecimal digits such as 0A1B2C3D (0A1B2C3D~2 for the second paragraph sharing it), or an alias $name an earlier operation's as defined"

// parseParagraphAddress checks a paragraph address; msg says what is
// wrong.
func parseParagraphAddress(s string) (a ParagraphAddress, msg string) {
	if name, ok := strings.CutPrefix(s, "$"); ok {
		if cli.ValidAlias(name) {
			return ParagraphAddress(s), ""
		}
		return "", fmt.Sprintf("%q is not a paragraph address: an alias is $ and a name of letters, digits and _ (not starting with a digit), and names the paragraph alone; %s", s, paragraphForm)
	}
	id, dup, hasDup := strings.Cut(s, "~")
	if s == strings.ToUpper(s) && model.IsStoredParaID(id) && (!hasDup || validDuplicate(dup)) {
		return ParagraphAddress(s), ""
	}
	return "", fmt.Sprintf("%q is not a paragraph address: %s", s, paragraphForm)
}

// badAddress records a malformed address in v at path: an
// invalid_operation (a value that breaks the address grammar, as in the
// other tools), not invalid_plan (the plan's shape).
func badAddress(d *cli.Decoder, v *cli.Value, path, format string, args ...any) {
	d.Fail(cli.CodeInvalidOperation, path, v, format, args...)
}

// badParagraph is badAddress for s, which stands where a paragraph is
// wanted. A cell of what an alias names ($n/row:1/cell:2) has a paragraph
// with an alias of its own, which the hint gives.
func badParagraph(d *cli.Decoder, v *cli.Value, path, s, msg string) {
	err := cli.Errorf(cli.CodeInvalidOperation, path, "%s", msg)
	alias, rest, _ := strings.Cut(s, "/row:")
	row, cell, _ := strings.Cut(rest, "/cell:")
	r, okRow := addressNumber(row)
	c, okCell := addressNumber(cell)
	if name, ok := strings.CutPrefix(alias, "$"); ok && cli.ValidAlias(name) && okRow && okCell && r > 0 && c > 0 {
		err.Hint = fmt.Sprintf("the paragraph of that cell is %s_r%dc%d", alias, r, c)
	}
	d.Add(err, v)
}

// DecodePlan implements cli.PlanDecoder.
func (a *ParagraphAddress) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	s, ok := planString(d, v, path)
	if !ok {
		return
	}
	p, msg := parseParagraphAddress(s)
	if msg != "" {
		badParagraph(d, v, path, s, msg)
		return
	}
	*a = p
}

// DecodePlan implements cli.PlanDecoder.
func (a *InsertAnchor) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	s, ok := planString(d, v, path)
	if !ok {
		return
	}
	if rest, ok := strings.CutPrefix(s, "table:"); ok {
		n, ok := addressNumber(rest)
		if !ok || n == 0 {
			badAddress(d, v, path, "%q is not a table address: a table anchor is table:N with N from 1, such as table:1", s)
			return
		}
		*a = InsertAnchor("table:" + strconv.FormatUint(uint64(n), 10))
		return
	}
	p, msg := parseParagraphAddress(s)
	if msg != "" {
		badParagraph(d, v, path, s, msg)
		return
	}
	*a = InsertAnchor(p)
}

// DecodePlan implements cli.PlanDecoder.
func (c *ParagraphContent) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	switch v.Kind {
	case cli.String:
		*c = ParagraphContent{Items: []string{v.Str}}
		return
	case cli.Array:
		items := make([]string, 0, len(v.Items))
		for _, e := range v.Items {
			if e.Kind != cli.String {
				bad(d, v, path, "html must be a string or a list of strings")
				return
			}
			items = append(items, e.Str)
		}
		*c = ParagraphContent{Items: items, List: true}
		return
	}
	bad(d, v, path, "html must be a string or a list of strings")
}

// DecodePlan implements cli.PlanDecoder.
func (h *SourceHash) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	s, ok := planString(d, v, path)
	if !ok {
		return
	}
	digits, ok := strings.CutPrefix(s, "sha256:")
	if _, err := hex.DecodeString(digits); !ok || len(digits) != 64 || strings.ToLower(digits) != digits || err != nil {
		bad(d, v, path, "source must be sha256:<64 lowercase hex>")
		return
	}
	*h = SourceHash(s)
}

// DecodePlan implements cli.PlanDecoder.
func (m *ChangeMode) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	cli.DecodeEnum(d, v, path, unitEnums["ChangeMode"], m)
}

// DecodePlan implements cli.PlanDecoder.
func (r *Redline) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	cli.DecodeEnum(d, v, path, unitEnums["Redline"], r)
}

// DecodePlan implements cli.PlanDecoder.
func (p *InsertPosition) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	cli.DecodeEnum(d, v, path, unitEnums["InsertPosition"], p)
}

// DecodePlan implements cli.PlanDecoder.
func (c *CommentStatus) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	cli.DecodeEnum(d, v, path, unitEnums["CommentStatus"], c)
}

// DecodePlan implements cli.PlanDecoder.
func (k *ChromeKind) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	cli.DecodeEnum(d, v, path, unitEnums["ChromeKind"], k)
}

// DecodePlan implements cli.PlanDecoder.
func (c *HighlightColor) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	cli.DecodeEnum(d, v, path, unitEnums["HighlightColor"], c)
}

// percentage is the value of a width in percent.
type percentage float64

// DecodePlan implements cli.PlanDecoder.
func (p *percentage) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	if f, ok := planNumber(d, v, path); ok {
		*p = percentage(f)
	}
}

// widthUnits are the other spellings of a width's unit that can only mean
// one: they are taken as it, and shown nowhere.
var widthUnits = map[string]string{"pt": "points", "percentage": "percent"}

// DecodePlan implements cli.PlanDecoder: an object whose unit names the
// kind, with a value for points and percent.
func (w *TableWidth) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	if v.Kind != cli.Object {
		bad(d, v, path, "expected an object with unit (auto, points or percent), found %s", v.Kind)
		return
	}
	u := v.Get("unit")
	if u == nil {
		bad(d, v, cli.Join(path, "unit"), "missing field \"unit\" (auto, points or percent)")
		return
	}
	unit, spelled := widthUnits[u.Str]
	if (u.Kind != cli.String || !spelled) &&
		!cli.DecodeEnum(d, u, cli.Join(path, "unit"), []string{"auto", "points", "percent"}, &unit) {
		return
	}
	*w = TableWidth{Unit: unit}
	switch unit {
	case "points":
		var f struct {
			Value Points `json:"value"`
		}
		d.Struct(v, path, &f, "unit")
		w.Points = f.Value
	case "percent":
		var f struct {
			Value percentage `json:"value"`
		}
		d.Struct(v, path, &f, "unit")
		w.Percent = float64(f.Value)
	default:
		var f struct{}
		d.Struct(v, path, &f, "unit")
	}
}

// DecodePlan implements cli.PlanDecoder: an object with a mode and a
// value, a multiple or a length in points by the mode.
func (l *LineSpacing) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	if v.Kind != cli.Object {
		bad(d, v, path, "expected an object with mode and value, found %s", v.Kind)
		return
	}
	*l = LineSpacing{}
	var content *cli.Value
	for _, m := range v.Members {
		switch m.Key {
		case "mode":
			var mode string
			if cli.DecodeEnum(d, m.Value, cli.Join(path, "mode"), []string{"multiple", "exact", "at_least"}, &mode) {
				l.Mode = mode
			}
		case "value":
			content = m.Value
		default:
			bad(d, m.Value, cli.Join(path, m.Key), "unknown field %q: line_spacing has mode and value", m.Key)
		}
	}
	switch {
	case v.Get("mode") == nil:
		bad(d, v, cli.Join(path, "mode"), "missing field \"mode\"")
	case content == nil:
		bad(d, v, cli.Join(path, "value"), "missing field \"value\"")
	case l.Mode == "multiple":
		f, ok := planNumber(d, content, cli.Join(path, "value"))
		if ok && f < 0 {
			badValue(d, content, cli.Join(path, "value"), "%s", lineMultipleMsg)
		}
		l.Multiple = f
	case l.Mode != "":
		l.Points.DecodePlan(content, cli.Join(path, "value"), d)
	}
}

// DecodePlan implements cli.PlanDecoder.
func (a *EquationAddress) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	s, ok := planString(d, v, path)
	if !ok {
		return
	}
	para, num, numbered := strings.Cut(s, equationInfix)
	p, msg := parseParagraphAddress(para)
	if msg != "" {
		badAddress(d, v, path, "%s", msg)
		return
	}
	*a = EquationAddress{Paragraph: p}
	if numbered {
		n, ok := addressNumber(num)
		if !ok {
			badAddress(d, v, path, "an equation address is <paragraph>/equation:N, N without a sign or a leading zero")
			return
		}
		a.N = &n
	}
}

// DecodePlan implements cli.PlanDecoder.
func (a *RevisionAuthor) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	s, ok := planString(d, v, path)
	if !ok {
		return
	}
	if s == "" {
		bad(d, v, path, "author must not be empty")
		return
	}
	*a = RevisionAuthor(s)
}

// DecodePlan implements cli.PlanDecoder: one revision address, or a list
// of paragraph addresses.
func (r *RevisionScope) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	switch v.Kind {
	case cli.String:
		id, ok := strings.CutPrefix(v.Str, "revision:")
		if !ok {
			bad(d, v, path, "at must be a revision address (revision:N, N the revision's decimal id, with ~k (k from 2) for the kth revision read lists with that id) or a list of paragraph addresses")
			return
		}
		if !isRevisionNumber(id) {
			// A malformed address is a value that breaks a rule, found with
			// the plan (5596cfd, contract section 6), as a malformed
			// paragraph address is.
			badAddress(d, v, path, "at must be a revision address (revision:N, N the revision's decimal id, with ~k (k from 2) for the kth revision read lists with that id) or a list of paragraph addresses")
			return
		}
		*r = RevisionScope{ID: id}
		return
	case cli.Array:
		out := RevisionScope{Paragraphs: make([]ParagraphAddress, len(v.Items))}
		for i, e := range v.Items {
			out.Paragraphs[i].DecodePlan(e, cli.Index(path, i), d)
		}
		*r = out
		return
	}
	bad(d, v, path, "at is a revision address (revision:7) or a list of paragraph addresses")
}

// isRevisionNumber reports whether s is a revision number as read shows
// it: the decimal id (no leading zero), optionally followed by "~k" (k from 2, no leading
// zero), as a repeated paragraph id is numbered.
func isRevisionNumber(s string) bool {
	id, dup, hasDup := strings.Cut(s, "~")
	return canonicalDigits(id) && (!hasDup || validDuplicate(dup))
}

// validDuplicate reports whether n is the N of a duplicated id's "~N":
// decimal, from 2, without a leading zero (as read numbers duplicates).
func validDuplicate(n string) bool {
	v, ok := addressNumber(n)
	return ok && v >= 2
}
