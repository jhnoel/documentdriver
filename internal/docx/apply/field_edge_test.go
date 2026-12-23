package apply

import (
	"regexp"
	"strings"
	"testing"
)

// fieldRuns is a complex field with instruction instr and result (runs).
func fieldRuns(instr, result string) string {
	mark := func(kind string) string { return `<w:r><w:fldChar w:fldCharType="` + kind + `"/></w:r>` }
	return mark("begin") + `<w:r><w:instrText>` + instr + `</w:instrText></w:r>` + mark("separate") + result + mark("end")
}

// plainRun is a run of text.
func plainRun(text string) string {
	return `<w:r><w:t xml:space="preserve">` + text + `</w:t></w:r>`
}

var (
	fldCharMark = regexp.MustCompile(`<w:fldChar w:fldCharType="(begin|separate|end)"/>`)
	commentMark = regexp.MustCompile(`<w:comment(RangeStart|RangeEnd|Reference) [^>]*/>`)
	markupTag   = regexp.MustCompile(`<[^>]*>`)
	instrRun    = regexp.MustCompile(`<w:instrText.*?</w:instrText>`)
)

// fieldLayout is the text of document part x with its complex fields as
// {result}, and a comment's range as [text] with * for its reference.
func fieldLayout(x string) string {
	x = instrRun.ReplaceAllString(x, "")
	x = fldCharMark.ReplaceAllStringFunc(x, func(m string) string {
		return map[string]string{"begin": "{", "separate": "", "end": "}"}[fldCharMark.FindStringSubmatch(m)[1]]
	})
	x = commentMark.ReplaceAllStringFunc(x, func(m string) string {
		return map[string]string{"RangeStart": "[", "RangeEnd": "]", "Reference": "*"}[commentMark.FindStringSubmatch(m)[1]]
	})
	return markupTag.ReplaceAllString(x, "")
}

// TestInsertBesideField: text.insert at the edge of a complex field's
// result puts the text outside the field, in both modes; text.replace of
// result text, and an insertion within it, stay in the result.
func TestInsertBesideField(t *testing.T) {
	page := fieldRuns("PAGE", plainRun("5"))
	oneRun := `<w:r><w:fldChar w:fldCharType="begin"/><w:instrText>PAGE</w:instrText><w:fldChar w:fldCharType="separate"/><w:t>5</w:t><w:fldChar w:fldCharType="end"/></w:r>`
	insert := func(rest string) string { return `[{"op":"text.insert","at":"0000000A",` + rest + `}]` }
	after, before := insert(`"position":"after","with":"Z"`), insert(`"position":"before","with":"Z"`)
	for _, c := range []struct{ name, body, ops, want string }{
		{"after", plainRun("a ") + page, after, "a {5}Z"},
		{"before", page + plainRun(" b"), before, "Z{5} b"},
		{"before the next text", page + plainRun("b"), insert(`"select":"b","position":"before","with":"Z"`), "{5}Zb"},
		{"after the result", page + plainRun("b"), insert(`"select":"5","position":"after","with":"Z"`), "{5}Zb"},
		{"one run", plainRun("a ") + oneRun, after, "a {5}Z"},
		{"one run, before", oneRun, before, "Z{5}"},
		{"nested", fieldRuns("REF o", plainRun("x ")+page), after, "{x {5}}Z"},
		{"nested, before", fieldRuns("REF o", page), before, "Z{{5}}"},
		{"adjacent", page + fieldRuns("PAGE", plainRun("6")), insert(`"select":"5","position":"after","with":"Z"`), "{5}Z{6}"},
		{"in an instruction", fieldRuns("IF</w:instrText></w:r>"+page+"<w:r><w:instrText>", plainRun("r")), after, "{{5}r}Z"},
		{"link in the result", fieldRuns("REF o", `<w:hyperlink w:anchor="b">`+plainRun("r")+`</w:hyperlink>`), after, "{r}Z"},
		{"field in a link", `<w:hyperlink w:anchor="b">` + plainRun("T") + page + `</w:hyperlink>`, after, "T{5}Z"},
		{"begun before", plainRun("r") + `<w:r><w:fldChar w:fldCharType="end"/></w:r>`, after, "r}Z"},
		{"html", plainRun("a ") + page, insert(`"position":"after","html":"Z"`), "a {5}Z"},
		{"within", fieldRuns("PAGE", plainRun("56")), insert(`"select":"5","position":"after","with":"Z"`), "{5Z6}"},
		{"replacement", page, `[{"op":"text.replace","at":"0000000A","select":"5","with":"5 Z"}]`, "{5 Z}"},
	} {
		for _, mode := range []string{"track", "direct"} {
			path := writeDocx(t, `<w:p w14:paraId="0000000A">`+c.body+`</w:p>`)
			r := commit(t, path, opsText(t, path, mode, c.ops))
			if r.Outcome != Committed {
				t.Errorf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
				continue
			}
			if got := fieldLayout(mainXML(t, path)); !strings.Contains(got, c.want) || len(got) != len(c.want) {
				t.Errorf("%s %s: %q, want %q", c.name, mode, got, c.want)
			}
		}
	}
}

// TestCommentBesideField: a comment whose range begins and ends with a
// field's result covers the whole field, its reference after it; one on
// a part of the result stays in it.
func TestCommentBesideField(t *testing.T) {
	field := fieldRuns("PAGE", plainRun("56"))
	for _, c := range []struct{ name, body, sel, want string }{
		{"paragraph", plainRun("a ") + field, "", "[a {56}]*"},
		{"field first", field + plainRun(" b"), "", "[{56} b]*"},
		{"whole result", plainRun("a ") + field, `"select":"56",`, "a [{56}]*"},
		{"part", plainRun("a ") + field, `"select":"6",`, "a {5[6]*}"},
		{"begun before", plainRun("r") + `<w:r><w:fldChar w:fldCharType="end"/></w:r>`, "", "[r]*}"},
	} {
		path := writeDocx(t, `<w:p w14:paraId="0000000A">`+c.body+`</w:p>`)
		r := commit(t, path, opsText(t, path, "direct", `[{"op":"comment.add","at":"0000000A",`+c.sel+`"text":"c"}]`))
		if r.Outcome != Committed {
			t.Errorf("%s: %s %+v", c.name, r.Outcome, r.Diagnostic)
			continue
		}
		if got := fieldLayout(mainXML(t, path)); got != c.want {
			t.Errorf("%s: %q, want %q", c.name, got, c.want)
		}
	}
}
