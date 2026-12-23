// Package ddrec records what the tests run, when DD_RECORD is set.
package ddrec

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"unicode/utf8"
)

var (
	dir  = os.Getenv("DD_RECORD")
	mu   sync.Mutex
	seen = map[string]bool{}
	out  *os.File
	// plans maps a decoded plan pointer to its text.
	plans sync.Map
)

// MaxDoc bounds a recorded blob.
const MaxDoc = 1 << 20

// On says whether recording is on.
func On() bool { return dir != "" }

// Rec is one record.
type Rec struct {
	K     string            `json:"k"`
	Fmt   string            `json:"fmt,omitempty"`
	Args  []string          `json:"args,omitempty"`
	Files map[string]string `json:"files,omitempty"`
	Sha   string            `json:"sha,omitempty"`
	Test  string            `json:"test,omitempty"`
}

// Blob stores b and returns its hash ("" when too large).
func Blob(b []byte) string {
	if len(b) > MaxDoc {
		return ""
	}
	s := sha256.Sum256(b)
	h := hex.EncodeToString(s[:])
	p := filepath.Join(dir, "blobs", h[:2], h)
	if _, err := os.Stat(p); err == nil {
		return h
	}
	if err := os.MkdirAll(filepath.Dir(p), 0o755); err != nil {
		panic(err)
	}
	t := p + "." + strconv.Itoa(os.Getpid())
	mu.Lock()
	defer mu.Unlock()
	if err := os.WriteFile(t, b, 0o644); err != nil {
		panic(err)
	}
	if err := os.Rename(t, p); err != nil {
		panic(err)
	}
	return h
}

// put appends r to the record, once per process.
func put(r Rec) {
	for _, a := range r.Args {
		if !utf8.ValidString(a) || strings.ContainsRune(a, 0) {
			return
		}
	}
	r.Test = filepath.Base(os.Args[0])
	if wd, err := os.Getwd(); err == nil {
		r.Test = wd
		if i := strings.Index(wd, "/internal/"); i >= 0 {
			r.Test = wd[i+10:]
		}
	}
	b, err := json.Marshal(r)
	if err != nil {
		return
	}
	mu.Lock()
	defer mu.Unlock()
	if seen[string(b)] {
		return
	}
	seen[string(b)] = true
	if out == nil {
		out, err = os.OpenFile(filepath.Join(dir, fmt.Sprintf("rec-%d.jsonl", os.Getpid())), os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o644)
		if err != nil {
			panic(err)
		}
	}
	out.Write(append(b, '\n'))
}

// ext returns the extension of p when it is a plain one.
func ext(p string) string {
	e := filepath.Ext(p)
	if len(e) > 6 || strings.ContainsAny(e, " !") {
		return ""
	}
	return e
}

var pathRe = regexp.MustCompile(`"((?:[^"\\]|\\/)+\.(?:png|PNG|jpg|jpeg|gif|bmp|emf|svg|txt|tiff?|webp))"`)

// planFiles moves the image files a plan names into files, by new names.
func planFiles(b []byte, files map[string]string) []byte {
	n := 0
	return pathRe.ReplaceAllFunc(b, func(m []byte) []byte {
		p := string(m[1 : len(m)-1])
		if strings.HasPrefix(p, "/ppt/") || strings.HasPrefix(p, "/visio/") || strings.HasPrefix(p, "/word/") || strings.HasPrefix(p, "/xl/") {
			return m
		}
		data, err := os.ReadFile(p)
		if err != nil {
			if filepath.IsAbs(p) {
				return []byte(`"missing` + ext(p) + `"`)
			}
			return m
		}
		n++
		h := Blob(data)
		if h == "" {
			return m
		}
		name := fmt.Sprintf("img%d%s", n, ext(p))
		files[name] = h
		return []byte(`"` + name + `"`)
	})
}

// CLI records a command line about to run; tool is "" for the program's own.
func CLI(tool string, args []string) {
	if !On() {
		return
	}
	files := map[string]string{}
	byPath := map[string]string{}
	var res []string
	if tool != "" {
		res = append(res, tool)
	}
	outNext := false
	name := func(p string, isOut bool) (string, bool) {
		if n, ok := byPath[p]; ok {
			return n, true
		}
		fi, err := os.Stat(p)
		e := ext(p)
		if err == nil && fi.IsDir() {
			if !strings.Contains(p, "/") {
				return p, true
			}
			byPath[p] = "adir"
			files["adir"] = "dir"
			return "adir", true
		}
		if err != nil {
			if isOut {
				n := "out" + e
				if _, err := os.Stat(filepath.Dir(p)); err != nil {
					n = "nodir/out" + e
				}
				byPath[p] = n
				return n, true
			}
			if strings.HasPrefix(p, "/") {
				byPath[p] = "missing" + e
				return "missing" + e, true
			}
			return p, true
		}
		// A pipe has nothing to read before the command runs, and waits.
		if !fi.Mode().IsRegular() {
			return "", false
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return "", false
		}
		base := "in"
		if isOut {
			base = "out"
		} else if e == ".json" {
			base = "plan"
			data = planFiles(data, files)
		} else if e == ".html" {
			base = "doc"
		}
		n := base + e
		for i := 2; files[n] != ""; i++ {
			n = fmt.Sprintf("%s%d%s", base, i, e)
		}
		h := Blob(data)
		if h == "" {
			return "", false
		}
		files[n] = h
		byPath[p] = n
		return n, true
	}
	tmp := strings.TrimSuffix(os.TempDir(), "/")
	for _, a := range args {
		pre, p := "", a
		isOut := outNext
		outNext = false
		if strings.HasPrefix(a, "--") {
			if k, v, ok := strings.Cut(a, "="); ok {
				pre, p, isOut = k+"=", v, k == "--out"
			}
		}
		if pre == "" && !isOut && strings.HasPrefix(a, "-") {
			outNext = a == "-o" || a == "--out"
			res = append(res, a)
			continue
		}
		if len(p) > 3000 || p == "" {
			res = append(res, a)
			continue
		}
		n, ok := name(p, isOut)
		if !ok {
			return
		}
		if strings.Contains(n, tmp+"/") {
			return
		}
		res = append(res, pre+n)
	}
	put(Rec{K: "cli", Args: res, Files: files})
}

// Doc records a document seen.
func Doc(b []byte) {
	if On() && len(b) > 0 {
		if h := Blob(b); h != "" {
			put(Rec{K: "doc", Sha: h})
		}
	}
}

// DocFile records the document at path.
func DocFile(path string) {
	if !On() {
		return
	}
	if fi, err := os.Stat(path); err != nil || !fi.Mode().IsRegular() || fi.Size() > MaxDoc {
		return
	}
	if b, err := os.ReadFile(path); err == nil {
		Doc(b)
	}
}

// Text records a text input: a plan (k "plan") or HTML ("html").
func Text(k, format string, b []byte) {
	if !On() || len(b) > 300_000 {
		return
	}
	files := map[string]string{}
	c := append([]byte(nil), b...)
	if k == "plan" {
		c = planFiles(c, files)
	}
	put(Rec{K: k, Fmt: format, Sha: Blob(c), Files: files})
}

// Bind remembers the text a plan was decoded from.
func Bind(p any, text []byte) {
	if On() && len(text) < 300_000 {
		plans.Store(p, append([]byte(nil), text...))
	}
}

// PlanText is the text plan p was decoded from, or nil.
func PlanText(p any) []byte {
	if v, ok := plans.Load(p); ok {
		return v.([]byte)
	}
	return nil
}

// Apply records a run of a plan on the document at path ("" for create).
func Apply(format, path string, plan []byte, flags ...string) {
	if !On() || plan == nil || len(plan) > 300_000 {
		if On() && plan == nil {
			put(Rec{K: "lost", Fmt: format})
		}
		return
	}
	files := map[string]string{}
	var args []string
	if path != "" {
		b, err := os.ReadFile(path)
		if err != nil {
			return
		}
		h := Blob(b)
		if h == "" {
			return
		}
		files["in."+format] = h
		args = append([]string{format, "apply"}, flags...)
		args = append(args, "in."+format, "plan.json")
	} else {
		args = append([]string{format, "create"}, flags...)
		args = append(args, "plan.json")
	}
	plan = planFiles(append([]byte(nil), plan...), files)
	files["plan.json"] = Blob(plan)
	put(Rec{K: "cli", Args: args, Files: files})
}

// Case records a command on document input.
func Case(format, cmd string, input []byte, rest ...string) {
	if !On() {
		return
	}
	if h := Blob(input); h != "" {
		put(Rec{K: "cli", Args: append([]string{format, cmd, "in." + format}, rest...), Files: map[string]string{"in." + format: h}})
	}
}

var jsonOut = func(v any) string {
	var b strings.Builder
	e := json.NewEncoder(&b)
	e.SetEscapeHTML(false)
	if err := e.Encode(v); err != nil {
		panic(errBad{})
	}
	return strings.TrimSuffix(b.String(), "\n")
}

type errBad struct{}

// Encode is a plan built from Go values as JSON text, nil when it has no text.
func Encode(base, extra string, names []string, specs []any) (text []byte) {
	defer func() {
		if r := recover(); r != nil {
			text = nil
		}
	}()
	var b strings.Builder
	b.WriteString("{")
	if base != "" {
		b.WriteString(`"base":` + jsonOut(base) + ",")
	}
	b.WriteString(extra + `"ops":[`)
	for i, s := range specs {
		if i > 0 {
			b.WriteString(",")
		}
		body := enc(reflect.ValueOf(s))
		b.WriteString(`{"op":` + jsonOut(names[i]))
		if body != "{}" {
			b.WriteString("," + body[1:])
		} else {
			b.WriteString("}")
		}
	}
	b.WriteString("]}")
	return []byte(b.String())
}

// snake converts a Go field name to its plan name.
func snake(s string) string {
	var b strings.Builder
	for i := range len(s) {
		c := s[i]
		if c >= 'A' && c <= 'Z' {
			if i > 0 && (s[i-1] < 'A' || s[i-1] > 'Z') {
				b.WriteByte('_')
			}
			c += 32
		}
		b.WriteByte(c)
	}
	return b.String()
}

// enc returns v as plan JSON; it panics on a value with no text form.
func enc(v reflect.Value) string {
	switch v.Kind() {
	case reflect.Pointer, reflect.Interface:
		if v.IsNil() {
			panic(errBad{})
		}
		return enc(v.Elem())
	case reflect.Slice, reflect.Array:
		parts := make([]string, v.Len())
		for i := range parts {
			parts[i] = enc(v.Index(i))
		}
		return "[" + strings.Join(parts, ",") + "]"
	case reflect.Map:
		return jsonOut(v.Interface())
	case reflect.Struct:
	default:
		return jsonOut(v.Interface())
	}
	t := v.Type()
	if f := v.FieldByName("Raw"); f.IsValid() {
		if f.String() == "" {
			panic(errBad{})
		}
		return jsonOut(f.String())
	}
	str := func(n string) string { return v.FieldByName(n).String() }
	switch t.Name() {
	case "CellValue":
		switch v.FieldByName("Kind").Uint() {
		case 0:
			return "null"
		case 1:
			return jsonOut(v.FieldByName("Num").Float())
		case 2:
			if strings.HasPrefix(str("Text"), "=") {
				return `{"text":` + jsonOut(str("Text")) + "}"
			}
			return jsonOut(str("Text"))
		case 3:
			return jsonOut(v.FieldByName("Bool").Bool())
		case 4:
			return `{"error":` + jsonOut(str("Text")) + "}"
		case 5, 6:
			return `{"date":` + jsonOut(str("Text")) + "}"
		case 7:
			return `{"time":` + jsonOut(str("Text")) + "}"
		}
		return jsonOut("=" + str("Text"))
	}
	if f := v.FieldByName("None"); f.IsValid() && f.Bool() {
		return `"none"`
	}
	var parts []string
	var walk func(v reflect.Value)
	walk = func(v reflect.Value) {
		t := v.Type()
		for i := range t.NumField() {
			f, fv := t.Field(i), v.Field(i)
			if !f.IsExported() {
				continue
			}
			tag, tagged := f.Tag.Lookup("json")
			if f.Anonymous && !tagged && f.Type.Kind() == reflect.Struct {
				walk(fv)
				continue
			}
			if tag == "-" {
				continue
			}
			name, _, _ := strings.Cut(tag, ",")
			opt := !tagged || f.Type.Kind() == reflect.Pointer || f.Tag.Get("plan") == "optional" || strings.Contains(tag, "omit")
			if _, ok := f.Tag.Lookup("default"); ok {
				opt = true
			}
			if opt && fv.IsZero() || fv.Kind() == reflect.Pointer && fv.IsNil() || fv.Kind() == reflect.Interface && fv.IsNil() {
				continue
			}
			if name == "" {
				name = snake(f.Name)
			}
			val := ""
			switch {
			case f.Name == "BgNone":
				name, val = "bg", `"none"`
			case f.Name == "BgHex":
				name, val = "bg", enc(fv)
			case f.Name == "VAlign":
				name, val = "valign", enc(fv)
			default:
				val = enc(fv)
			}
			parts = append(parts, jsonOut(name)+":"+val)
		}
	}
	walk(v)
	return "{" + strings.Join(parts, ",") + "}"
}
