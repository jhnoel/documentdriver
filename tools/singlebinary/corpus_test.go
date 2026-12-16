package singlebinary

import (
	"archive/zip"
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	docxcli "github.com/jhnoel/documentdriver/internal/docx/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
	pptxcli "github.com/jhnoel/documentdriver/internal/pptx/cli"
	"github.com/jhnoel/documentdriver/internal/repo"
	"github.com/jhnoel/documentdriver/internal/testdeck"
	vsdxcli "github.com/jhnoel/documentdriver/internal/vsdx/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
	xlsxcli "github.com/jhnoel/documentdriver/internal/xlsx/cli"
)

// testCase is one command line of one format, as the old binary took it.
type testCase struct {
	group, format string
	args          []string
	stdin         string
	// files are put in the working directory first, by name.
	files map[string]string
	// noDocument marks a command line with no document to recognise a
	// format from: only the named form is run.
	noDocument bool
}

// apps are the formats' command tables, from which the help and usage
// cases are derived.
func apps() []*cli.App {
	return []*cli.App{docxcli.App("9.9.9"), pptxcli.App("9.9.9"), xlsxcli.App("9.9.9"), vsdxcli.App("9.9.9")}
}

// perCorpus is how many documents of one corpus are read: an even sample
// of it, by name.
const perCorpus = 200

// builder collects the cases.
type builder struct {
	t     *testing.T
	root  string
	cases []testCase
	// docs are the well-formed documents, by format; the first of each
	// is the one the usage cases name.
	docs map[string][]string
}

// add appends a case.
func (b *builder) add(c testCase) { b.cases = append(b.cases, c) }

// write writes a file into a fresh directory and returns its path.
func (b *builder) write(name string, body []byte) string {
	b.t.Helper()
	path := filepath.Join(b.t.TempDir(), name)
	if err := os.WriteFile(path, body, 0o600); err != nil {
		b.t.Fatal(err)
	}
	return path
}

// read returns a file's bytes.
func (b *builder) read(path string) []byte {
	b.t.Helper()
	body, err := os.ReadFile(path)
	if err != nil {
		b.t.Fatal(err)
	}
	return body
}

// walk returns the files under dir with the extension, sorted by path.
func (b *builder) walk(dir, ext string) []string {
	b.t.Helper()
	var out []string
	err := filepath.WalkDir(dir, func(path string, d fs.DirEntry, err error) error {
		if err == nil && d.Type().IsRegular() && strings.EqualFold(filepath.Ext(path), ext) {
			out = append(out, path)
		}
		return err
	})
	if err != nil {
		b.t.Fatal(err)
	}
	return out
}

// documents fills docs with the committed fixtures and, for every corpus
// variable that is set, a sample of its documents.
func (b *builder) documents(create func(format string, args ...string) string) {
	b.t.Helper()
	html := b.write("in.html", []byte("<h1>Title</h1><p>One <b>bold</b> word</p><table><tbody><tr><td><p>a</p></td></tr></tbody></table>"))
	b.docs = map[string][]string{"docx": {create("docx", html)}, "xlsx": {create("xlsx")}, "vsdx": {create("vsdx")}}
	b.docs["docx"] = append(b.docs["docx"], b.walk(filepath.Join(b.root, "testdata", "docx"), ".docx")...)
	b.docs["docx"] = append(b.docs["docx"], b.walk(filepath.Join(b.root, "tools", "oracle", "testdata", "write"), ".docx")...)
	b.docs["xlsx"] = append(b.docs["xlsx"], b.walk(filepath.Join(b.root, "testdata", "xlsx"), ".xlsx")...)
	decks := testdeck.All(b.t)
	for _, name := range []string{"minimal", "quirky", "soffice", "diagram"} {
		b.docs["pptx"] = append(b.docs["pptx"], decks[name])
	}
	dirs, err := os.ReadDir(filepath.Join(b.root, "testdata", "vsdx"))
	if err != nil {
		b.t.Fatal(err)
	}
	for _, d := range dirs {
		if regexp.MustCompile(`^v\d`).MatchString(d.Name()) {
			b.docs["vsdx"] = append(b.docs["vsdx"], vsdxtest.Fixture(b.t, d.Name()))
		}
	}
	for _, a := range apps() {
		dir := os.Getenv(strings.ToUpper(a.Tool) + "_CORPUS")
		if dir == "" {
			b.t.Logf("%s: no corpus set", a.Tool)
			continue
		}
		all := b.walk(dir, "."+a.Tool)
		n := min(perCorpus, len(all))
		for i := range n {
			b.docs[a.Tool] = append(b.docs[a.Tool], all[i*len(all)/n])
		}
		b.t.Logf("%s: %d of the corpus's %d documents", a.Tool, n, len(all))
	}
}

// opLine matches an operation's line in `help ops`.
var opLine = regexp.MustCompile(`(?m)^([a-z]+(?:[._][a-z]+)+) `)

// helps adds the help of every format, command, topic and operation, and
// the version.
func (b *builder) helps() {
	for _, a := range apps() {
		topics := []string{"nope", "", "docx", "read read"}
		for _, c := range a.Commands {
			topics = append(topics, c.Name)
			b.add(testCase{group: "help", format: a.Tool, args: []string{c.Name, "--help"}, noDocument: true})
			b.add(testCase{group: "help", format: a.Tool, args: []string{c.Name, "-h"}, noDocument: true})
		}
		for name := range a.Topics {
			topics = append(topics, name)
		}
		ops := opLine.FindAllStringSubmatch(a.Topics["ops"](), -1)
		if len(ops) < 5 {
			b.t.Fatalf("%s: `help ops` lists %d operations", a.Tool, len(ops))
		}
		for _, m := range ops {
			topics = append(topics, m[1])
		}
		for _, topic := range topics {
			b.add(testCase{group: "help", format: a.Tool, args: []string{"help", topic}, noDocument: true})
		}
		for _, args := range [][]string{{"help"}, {"--help"}, {"-h"}, {"--version"}, {"help", "read", "find"}} {
			b.add(testCase{group: "help", format: a.Tool, args: args, noDocument: true})
		}
		// One operation with nothing in it: the message and the hint.
		for _, m := range ops {
			b.add(testCase{group: "empty operation", format: a.Tool, args: []string{"apply", b.docs[a.Tool][0], "-", "--dry-run"}, stdin: `{"ops":[{"op":"` + m[1] + `"}]}`})
		}
	}
}

// usages adds the command lines that are wrong, derived from the tables:
// for every command no arguments, one too many, an unknown flag, and for
// every flag a missing, a repeated, an unknown and an empty value.
func (b *builder) usages() {
	for _, a := range apps() {
		for _, args := range [][]string{nil, {"frob"}, {"frob", "x"}, {"--nope"}, {"READ"}, {""}, {"-"}, {"/no/such"}, {"rea"}} {
			b.add(testCase{group: "usage", format: a.Tool, args: args, noDocument: true})
		}
		for _, other := range []string{"read", "find", "apply", "xml", "media", "render", "create", "diff", "validate"} {
			b.add(testCase{group: "usage", format: a.Tool, args: []string{other}, noDocument: true})
		}
		for _, c := range a.Commands {
			base := []string{c.Name}
			for i := range c.Args {
				switch {
				case i == 0 && !c.NoDocument:
					base = append(base, b.docs[a.Tool][0])
				default:
					base = append(base, "x")
				}
			}
			row := func(more ...string) {
				b.add(testCase{group: "usage", format: a.Tool, args: append(append([]string{}, base...), more...), noDocument: c.NoDocument || len(c.Args) == 0})
			}
			row("--no-such-flag")
			row("extra", "words", "here")
			row("--pretty=yes")
			row("-x")
			for _, f := range append([]cli.Flag{{Name: "pretty"}}, c.Flags...) {
				row("--"+f.Name, "nope")
				row("--"+f.Name, "nope", "--"+f.Name, "nope")
				row("--" + f.Name)
				row("--" + f.Name + "=")
				for _, v := range f.Enum {
					row("--"+f.Name, v)
				}
			}
		}
	}
}

// damaged adds files that are not a usable document of the format, and
// documents of the other formats under its name.
func (b *builder) damaged() {
	b.t.Helper()
	for _, a := range apps() {
		f := a.Tool
		good := b.docs[f][0]
		edit := func(name string, change func(member, body string) (string, bool)) string {
			r, err := zip.OpenReader(good)
			if err != nil {
				b.t.Fatal(err)
			}
			defer func() { _ = r.Close() }()
			var members []opc.ZipMember
			for _, f := range r.File {
				body, err := fs.ReadFile(r, f.Name)
				if err != nil {
					b.t.Fatal(err)
				}
				if text, keep := change(f.Name, string(body)); keep {
					members = append(members, opc.ZipMember{Name: f.Name, Body: text})
				}
			}
			out, err := opc.BuildZip(members...)
			if err != nil {
				b.t.Fatal(err)
			}
			return b.write(name+"."+f, out)
		}
		drop := func(part string) func(string, string) (string, bool) {
			return func(member, body string) (string, bool) { return body, member != part }
		}
		swap := func(part, from, to string) func(string, string) (string, bool) {
			return func(member, body string) (string, bool) {
				if member == part {
					if !strings.Contains(body, from) {
						b.t.Fatalf("%s of the %s document has no %s", part, f, from)
					}
					body = strings.Replace(body, from, to, 1)
				}
				return body, true
			}
		}
		second := `<Relationship Id="rIdSecond" Type="` + ctypes.RelOfficeDocument + `" Target="x.xml"/></Relationships>`
		whole := b.read(good)
		files := []string{
			b.write("text."+f, []byte("hello")), b.write("empty."+f, nil),
			b.write("ole."+f, append([]byte("\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"), make([]byte, 504)...)),
			b.write("cut."+f, whole[:len(whole)/2]), b.write("noext", whole),
			edit("no-rels", drop("_rels/.rels")), edit("no-types", drop("[Content_Types].xml")),
			edit("two-mains", swap("_rels/.rels", "</Relationships>", second)),
			edit("broken-rels", swap("_rels/.rels", "</Relationships>", "")),
			edit("odd-type", func(member, body string) (string, bool) {
				if member == "[Content_Types].xml" {
					body = strings.ReplaceAll(body, "main+xml", "odd+xml")
				}
				return body, true
			}),
			b.t.TempDir(), filepath.Join(b.t.TempDir(), "absent."+f),
		}
		for _, o := range apps() {
			if o.Tool != f {
				files = append(files, b.write(o.Tool+"."+f, b.read(b.docs[o.Tool][0])))
			}
		}
		for _, file := range files {
			for _, c := range a.Commands {
				if c.NoDocument || len(c.Args) == 0 {
					continue
				}
				args := []string{c.Name, file}
				for range c.Args[1:] {
					args = append(args, good)
				}
				if c.Name == "apply" {
					args = []string{c.Name, file, "-", "--dry-run"}
				}
				if f == "vsdx" && c.Name == "render" {
					args = append(args, "--page", "page0", "--renderer", "svg", "-o", "out.png")
				}
				b.add(testCase{group: "damaged or foreign file", format: f, args: args, stdin: `{"ops":[]}`})
			}
		}
	}
}

// firstMatch returns the first match of re's group in text, or def.
func firstMatch(re, text, def string) string {
	if m := regexp.MustCompile(re).FindStringSubmatch(text); m != nil {
		return m[1]
	}
	return def
}

// reads adds every read-only command over every document. run gives the
// old binary's output, from which a real address is taken.
func (b *builder) reads(run func(format string, args ...string) string) {
	for _, a := range apps() {
		f := a.Tool
		for _, doc := range b.docs[f] {
			add := func(args ...string) {
				b.add(testCase{group: "read-only commands", format: f, args: append([]string{args[0], doc}, args[1:]...)})
			}
			add("read")
			add("read", "--pretty")
			listing := run(f, "read", doc)
			switch f {
			case "docx":
				for _, kind := range []string{"comments", "revisions", "bookmarks", "styles", "assets"} {
					add("read", "--kind", kind)
				}
				add("read", "--view", "final")
				add("read", "--view", "original")
				add("find", "the", "--ignore-case")
				add("validate")
				add("diff", b.docs[f][0])
				add("xml")
				add("xml", "/word/document.xml")
				add("xml", firstMatch(`"id":\s*"([0-9A-F]{8})"`, listing, "0A1B2C3D"))
			case "pptx":
				slide := firstMatch(`(slide\d+)"`, listing, "slide1")
				for _, more := range [][]string{nil, {"--detail", "full"}, {"--detail", "sites"}, {"--format", "svg"}, {"--pretty"}, {"--units", "emu"}, {"--region", "0,0,200,200"}} {
					add(append([]string{"read", "--slide", slide}, more...)...)
				}
				add("xml", firstMatch(`"(slide\d+/s\d+)"`, run(f, "read", doc, "--slide", slide), "slide1/s2"))
			case "xlsx":
				sheet := firstMatch(`"(sheet:[^"\\]+)"`, listing, "sheet:Sheet1")
				for _, view := range []string{"cells", "values", "formulas"} {
					add("read", "--sheet", sheet, "--view", view, "--limit", "500")
				}
				add("read", "--sheet", sheet, "--detail", "styles", "--limit", "50")
				for _, kind := range []string{"names", "tables", "styles", "comments"} {
					add("read", "--kind", kind)
				}
				add("find", "a", "--limit", "20")
				add("find", "a", "--view", "formulas")
			case "vsdx":
				page := firstMatch(`"(page\d+)"`, listing, "page0")
				for _, more := range [][]string{nil, {"--detail", "full"}, {"--detail", "sites"}, {"--format", "svg"}, {"--pretty"}, {"--units", "in"}} {
					add(append([]string{"read", "--page", page}, more...)...)
				}
				shapes := run(f, "read", doc, "--page", page)
				add("xml", firstMatch(`"(page\d+/s\d+)"`, shapes, "page0/s1"))
				add("media", firstMatch(`"(page\d+/s\d+)","kind":"(?:picture|image|foreign)"`, shapes, "page0/s1"), "-o", "image.bin")
				add("find", "a", "--limit", "20")
				add("render", "--page", page, "--renderer", "svg", "-o", "page.png")
			}
		}
	}
}

// sha returns the base a plan states for a file.
func sha(body []byte) string {
	sum := sha256.Sum256(body)
	return "sha256:" + hex.EncodeToString(sum[:])
}

// writes adds apply and create: the plans of the conformance gate, the
// bench and the write baseline, and a few for the two formats that have
// none, each as a dry run and with its output file compared.
func (b *builder) writes() {
	b.t.Helper()
	// Fixed ids and clock, so two runs write the same bytes.
	fixed := map[string][]string{"docx": {"--clock", "2000-01-01T00:00:00Z"}}
	for _, f := range []string{"pptx", "xlsx", "vsdx"} {
		fixed[f] = []string{"--seed", "0", "--clock", "2000-01-01T00:00:00Z"}
	}
	assets := map[string]string{"assets/a.png": string(onePixel)}
	apply := func(group, f, doc, plan string) {
		for _, more := range [][]string{{"--dry-run"}, {"-o", "out." + f}} {
			args := append([]string{"apply", doc, "-"}, more...)
			b.add(testCase{group: group, format: f, args: append(args, fixed[f]...), stdin: plan, files: assets})
		}
	}
	for f, plans := range authored {
		for _, plan := range plans {
			for _, doc := range b.docs[f][:min(8, len(b.docs[f]))] {
				apply("authored plans", f, doc, plan)
			}
		}
		// In place, with the base checked, --changed ids and --pretty; a
		// stale base; a plan that is not JSON; a plan file.
		doc := b.docs[f][0]
		body := b.read(doc)
		withBase := func(base string) string { return strings.Replace(plans[0], `{`, `{"base":"`+base+`",`, 1) }
		for _, plan := range []string{withBase(sha(body)), withBase("sha256:" + strings.Repeat("0", 64)), "{", `{"ops":[]}`, `{"nope":1,"ops":[{"op":"nope"}]}`} {
			b.add(testCase{group: "in place, bases and bad plans", format: f, files: map[string]string{"in." + f: string(body), "plan.json": plan},
				args: append([]string{"apply", "in." + f, "plan.json", "-o", "in." + f, "--changed", "ids", "--pretty"}, fixed[f]...)})
		}
		b.add(testCase{group: "in place, bases and bad plans", format: f, args: []string{"apply", doc, "absent.json", "-o", "x"}})
	}
	for _, path := range b.walk(filepath.Join(b.root, "tools", "conformance", "plans"), ".json") {
		for _, doc := range b.docs["pptx"][:4] {
			apply("conformance plans", "pptx", doc, string(b.read(path)))
		}
	}
	if corpus := os.Getenv("PPTX_CORPUS"); corpus != "" {
		for _, path := range b.walk(filepath.Join(b.root, "eval", "plans"), ".json") {
			var task struct {
				Deck struct{ Path string }
			}
			name := strings.TrimSuffix(filepath.Base(path), ".json")
			if err := json.Unmarshal(b.read(filepath.Join(b.root, "eval", "tasks", name, "task.json")), &task); err != nil {
				b.t.Fatal(err)
			}
			apply("eval/plans", "pptx", filepath.Join(corpus, task.Deck.Path), string(b.read(path)))
		}
	}
	// LibreOffice: each case is refused the same way where it is not installed.
	b.add(testCase{group: "LibreOffice", format: "pptx", args: []string{"render", b.docs["pptx"][2], "--slide", "slide1", "--overlay", "ids", "-o", "out.png"}})
	b.add(testCase{group: "LibreOffice", format: "vsdx", args: []string{"render", b.docs["vsdx"][1], "--page", "page0", "--renderer", "libreoffice", "-o", "out.png"}})
	b.add(testCase{group: "LibreOffice", format: "xlsx", args: append([]string{"apply", b.docs["xlsx"][0], "-", "--recalc", "-o", "out.xlsx"}, fixed["xlsx"]...), stdin: authored["xlsx"][0]})
	b.creates(fixed)
	b.baseline(fixed["docx"])
}

// creates adds the create commands: docx's HTML and the other two
// formats' optional plan.
func (b *builder) creates(fixed map[string][]string) {
	b.t.Helper()
	create := func(f string, stdin string, args ...string) {
		b.add(testCase{group: "create", format: f, args: append([]string{"create"}, args...), stdin: stdin, noDocument: true})
	}
	for _, html := range append(b.walk(filepath.Join(b.root, "tools", "conformance", "docx"), ".html"),
		b.write("a.html", []byte("<p>x</p>")), b.write("image.html", []byte(`<p><img src="assets/x.png" alt="x"></p>`)), b.write("bad.html", []byte("<p"))) {
		create("docx", "", html, "-o", "out.docx")
		create("docx", string(b.read(html)), "-", "--dry-run", "--pretty")
	}
	for _, f := range []string{"xlsx", "vsdx"} {
		create(f, "", append([]string{"-o", "out." + f}, fixed[f]...)...)
		create(f, "", append([]string{"--dry-run"}, fixed[f]...)...)
		for _, plan := range authored[f] {
			create(f, plan, append([]string{"-", "-o", "out." + f}, fixed[f]...)...)
		}
	}
	for _, plan := range b.walk(filepath.Join(b.root, "testdata", "vsdx", "create", "plans"), ".json") {
		create("vsdx", "", append([]string{plan, "-o", "out.vsdx"}, fixed["vsdx"]...)...)
	}
}

// baseline adds the plans of the docx write baseline, in both change
// modes, whose document is on this machine.
func (b *builder) baseline(fixed []string) {
	b.t.Helper()
	dirs := map[string]string{
		"write": filepath.Join(b.root, "tools", "oracle", "testdata", "write"), "authored": filepath.Join(b.root, "testdata", "docx"),
		"corpus-lo": os.Getenv("DOCX_CORPUS"), "fixtures": os.Getenv("DOCXDRIVER_REPO"),
	}
	left := map[string]int{}
	for _, path := range b.walk(filepath.Join(b.root, "tools", "oracle", "baseline", "write", "plans"), ".jsonl") {
		for line := range bytes.Lines(b.read(path)) {
			var p struct {
				Set, File, Plan, Author string
				Ops                     json.RawMessage
			}
			if err := json.Unmarshal(line, &p); err != nil {
				b.t.Fatalf("%s: %v", path, err)
			}
			if dirs[p.Set] == "" {
				left[p.Set]++
				continue
			}
			doc := filepath.Join(dirs[p.Set], p.File)
			base := sha(b.read(doc))
			for i, mode := range []string{"track", "direct"} {
				plan := fmt.Sprintf(`{"base":%q,"author":"A","change_mode":%q,"ops":%s}`, base, mode, p.Ops)
				if p.Plan != "" {
					plan = strings.NewReplacer("$BASE", base, "$MODE", mode).Replace(p.Plan)
				}
				// The dry run of one mode and the output file of both.
				b.add(testCase{group: "docx write baseline", format: "docx", args: append([]string{"apply", doc, "-", "-o", "out.docx"}, fixed...), stdin: plan})
				if i == 0 {
					b.add(testCase{group: "docx write baseline", format: "docx", args: append([]string{"apply", doc, "-", "--dry-run"}, fixed...), stdin: plan})
				}
			}
		}
	}
	for set, n := range left {
		b.t.Logf("docx write baseline: %d plans left out: set %s has no directory", n, set)
	}
}

// onePixel is a 1x1 PNG, the picture the plans name.
var onePixel = []byte("\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\rIDATx\x9cc\xf8\xcf\xc0\xf0\x1f\x00\x05\x00\x01\xff\x89\x99=\x1d\x00\x00\x00\x00IEND\xaeB`\x82")

// authored are plans for the formats: most apply to a created document,
// some are refused, for the messages.
var authored = map[string][]string{
	"docx": {
		`{"change_mode":"direct","ops":[{"op":"document.set_properties","title":"T"}]}`,
		`{"change_mode":"direct","ops":[{"op":"text.replace","at":"DEADBEEF","select":"a","with":"b"}]}`,
	},
	"pptx": {
		`{"ops":[{"op":"document.set_properties","title":"T"}]}`,
		`{"ops":[{"op":"object.add","at":"slide1","kind":"shape","geom":"rect","name":"N","box":[10,10,50,50],"html":"<p>x</p>"}]}`,
		`{"ops":[{"op":"object.delete","at":"slide1/s999"}]}`,
		`{"ops":[{"op":"object.move","at":"slide1/s2","dx":"a"}]}`,
	},
	"xlsx": {
		`{"ops":[{"op":"range.set","at":"Sheet1!A1","values":[["Item",1],["B","=B1*2"],[null,""]]}]}`,
		`{"ops":[{"op":"cell.set","at":"Sheet1!C3","value":true},{"op":"row.insert","at":"Sheet1!2:2","position":"before"}]}`,
		`{"ops":[{"op":"sheet.add","name":"New"},{"op":"cell.set","at":"New!A1","value":"=SUM(Sheet1!A1:B2)"}]}`,
		`{"ops":[{"op":"cell.set","at":"Nope!A1","value":1}]}`,
		`{"ops":[{"op":"cell.set","at":"Sheet1!ZZZZ1","value":{"a":1}}]}`,
	},
	"vsdx": {
		`{"ops":[{"op":"object.add","at":"page0","geom":"rect","as":"a","box":[72,72,144,72],"html":"<p>Start</p>"},{"op":"object.add","at":"page0","geom":"ellipse","as":"b","box":[360,72,144,72]},{"op":"object.add","at":"page0","kind":"connector","from_glue":"$a:2","to_glue":"$b:4"}]}`,
		`{"ops":[{"op":"page.rename","at":"page0","name":"Renamed"}]}`,
		`{"ops":[{"op":"text.set","at":"page0/s1","html":"<p>New</p>"}]}`,
		`{"ops":[{"op":"object.delete","at":"page0/s999"}]}`,
	},
}

// repoRoot returns the repository's root.
func repoRoot(t *testing.T) string {
	t.Helper()
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	return root
}
