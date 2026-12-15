package model

import (
	"strings"
	"unicode"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// MinShownSizeTwips and MaxShownSizeTwips bound the w:sz values read
// shows, as the length they store in twips (HpsMeasure): font-size from
// 0.5pt to 100000pt.
const (
	MinShownSizeTwips = 10
	MaxShownSizeTwips = 2000000
)

// RunFont is the font name a w:rFonts n gives the text read shows: its
// w:ascii, else its w:hAnsi, as written. An empty name (blank, or only
// quotes) names no font and is passed over. ok is false when n names
// none.
func RunFont(n *tree.Node) (name string, ok bool) {
	for _, a := range [...]string{"ascii", "hAnsi"} {
		v, has := Attr(n, a)
		if has && strings.Trim(strings.TrimFunc(v, unicode.IsSpace), `'"`) != "" {
			return v, true
		}
	}
	return "", false
}

// fontShown reports whether read can show font name v as a CSS
// font-family: at most 127 bytes once trimmed of space and quotes, no
// control characters, none of ; < > { } \ !, no url( and not "unset".
func fontShown(v string) bool {
	t := strings.TrimFunc(v, unicode.IsSpace)
	name := strings.Trim(t, `'"`)
	return len(name) <= 127 && !strings.ContainsFunc(t, func(r rune) bool {
		return unicode.IsControl(r) || strings.ContainsRune(";<>{}\\!", r)
	}) && !strings.Contains(ascii.Lower(t), "url(") && !ascii.EqualFold(t, "unset")
}

// BadRunValue returns, for a run property element n (a child of a
// w:rPr) that read shows, why its value is one read cannot show: a value
// outside its schema type, or one CSS cannot carry (a font size out of
// range, a font name CSS cannot hold). It returns "" for a value read
// shows and for every other element. Read and the write side's direct
// formatting both leave a bad value out, property by property, and keep
// the run's other properties: the text shows what it inherits.
func BadRunValue(n *tree.Node) string {
	if !IsElement(n) { // by local name, as read collects run properties
		return ""
	}
	val, has := Attr(n, "val")
	switch n.Local() {
	case "b", "i", "strike":
		if has && schema.CheckAttr("w:CT_OnOff", "val", val) != nil {
			return "not an on/off value"
		}
	case "u":
		if has && val != "0" && val != "false" && val != "off" && schema.CheckAttr("w:CT_Underline", "val", val) != nil {
			return "not an underline style"
		}
	case "vertAlign":
		if schema.CheckAttr("w:CT_VerticalAlignRun", "val", val) != nil {
			return "not a vertical alignment"
		}
	case "color":
		if schema.CheckAttr("w:CT_Color", "val", val) != nil {
			return "not a color (six hex digits or auto)"
		}
	case "highlight":
		if schema.CheckAttr("w:CT_Highlight", "val", val) != nil {
			return "not a highlight color"
		}
	case "sz":
		if t, ok := HpsMeasure(val); !ok || t < MinShownSizeTwips || t > MaxShownSizeTwips {
			return "not a font size read can show (0.5pt to 100000pt)"
		}
	case "rFonts":
		if name, ok := RunFont(n); ok && !fontShown(name) {
			return "a font name CSS cannot hold"
		}
	}
	return ""
}

// BadRunValueShown is how a note names a bad run property value n: its
// element and the value, the font name for a w:rFonts.
func BadRunValueShown(n *tree.Node) string {
	v := AttrOr(n, "val")
	if n.Local() == "rFonts" {
		v, _ = RunFont(n)
	}
	return "w:" + n.Local() + ` "` + v + `"`
}
