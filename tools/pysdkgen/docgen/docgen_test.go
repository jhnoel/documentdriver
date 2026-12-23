package docgen

import (
	"go/parser"
	"go/token"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/repo"
	"github.com/jhnoel/documentdriver/tools/internal/sdkwords"
	"github.com/jhnoel/documentdriver/tools/pysdkgen/tables"
)

// spaces matches a run of white space, which wrapping may change.
var spaces = regexp.MustCompile(`\s+`)

// flat returns s with every run of white space as one space and none
// after an opening parenthesis.
func flat(s string) string { return strings.ReplaceAll(spaces.ReplaceAllString(s, " "), "( ", "(") }

// generated returns the generated file of the package, or fails.
func generated(t *testing.T, name string) string {
	t.Helper()
	files, err := Outputs()
	if err != nil {
		t.Fatal(err)
	}
	data, ok := files[packageDir+name]
	if !ok {
		t.Fatalf("%s is not generated", name)
	}
	return string(data)
}

// defRE matches a method or function definition: its indent, name and
// parameters.
var defRE = regexp.MustCompile(`(?ms)^( *)def (\w+)\((.*?)\) -> [^\n]*:$`)

// TestMethods holds each format to exactly the methods and module-level
// functions of docs/python-sdk-design.md, section 6.
func TestMethods(t *testing.T) {
	want := map[string]string{
		"docx": "read find apply apply_dry_run diff validate xml xml_bytes create create_dry_run",
		"pptx": "read read_svg apply apply_dry_run xml xml_bytes render",
		"vsdx": "read read_svg find xml xml_bytes media apply apply_dry_run create create_dry_run render",
		"xlsx": "read find apply apply_dry_run create create_dry_run",
	}
	banned := regexp.MustCompile(`\b(seed|clock|pretty|out|dry_run|format):`)
	for format, names := range want {
		var methods, functions []string
		for _, m := range defRE.FindAllStringSubmatch(generated(t, format+"/__init__.py"), -1) {
			if m[1] == "" {
				functions = append(functions, m[2])
			} else {
				methods = append(methods, m[2])
			}
			if hit := banned.FindString(m[3]); hit != "" {
				t.Errorf("%s: %s takes the parameter %s", format, m[2], hit)
			}
		}
		if got := strings.Join(methods, " "); got != names {
			t.Errorf("%s methods: %s\nwant: %s", format, got, names)
		}
		module := "open help"
		if strings.Contains(names, "create") {
			module = "open create create_dry_run help"
		}
		if got := strings.Join(functions, " "); got != module {
			t.Errorf("%s functions: %s\nwant: %s", format, got, module)
		}
	}
}

// TestSignatures holds signatures and bodies to the ones the design
// spells out.
func TestSignatures(t *testing.T) {
	want := map[string][]string{
		"docx": {
			`def find(self, query: str, *, ignore_case: bool = False, view: Optional[Literal["markup", "final", "original"]] = None) -> Result:`,
			`return self._json("find", (("--ignore-case", ignore_case), ("--view", view)), (query,))`,
			`def validate(self, *, against: Optional[Union["Document", Source]] = None) -> Result:`,
			`return self._json("validate", (("--against", None if against is None else Other(against)),))`,
			`def apply(self, plan: PlanInput, *, changed: Optional[Literal["ids", "full"]] = None, files: Optional[Files] = None) -> "Applied[Document]":`,
			`return self._apply(plan, (("--changed", changed),), files=files)`,
			`@classmethod def create(cls, html: Text, *, files: Optional[Files] = None, engine: Optional[Engine] = None) -> "Created[Document]":`,
			`return cls._create(text_bytes(html), (), files=files, engine=engine)`,
			`def diff(self, other: Union["Document", Source], *, changed: Optional[Literal["ids", "full"]] = None) -> Result:`,
			`return self._json("diff", (("--changed", changed),), (Other(other),))`,
			`def xml(self, part_or_address: Optional[str] = None) -> str:`,
			`return self._bytes("xml", (), () if part_or_address is None else (part_or_address,))`,
		},
		"pptx": {
			`return self._text("read", (("--slide", slide), ("--format", "svg"), ("--detail", detail), ("--ids", ids), ("--region", region), ("--units", units)))`,
			`region: Optional[Sequence[float]] = None`,
			`return self._text("xml", (), (address,))`,
		},
		"vsdx": {
			`def render(self, *, page: Optional[str] = None, overlay: Optional[Union[str, Sequence[str]]] = None, ids: Optional[Union[str, Sequence[str]]] = None, scale: Optional[float] = None, renderer: Optional[Literal["auto", "libreoffice", "svg"]] = None) -> Output:`,
			`return self._file("media", (), (address,))`,
		},
		"xlsx": {
			`def read(self, *, sheet: Optional[str] = None, range: Optional[str] = None, view: Optional[Literal["cells", "values", "formulas"]] = None, group: bool = False, limit: Optional[int] = None, kind: Optional[Literal["workbook", "names", "tables", "styles", "comments"]] = None, detail: Optional[Literal["styles"]] = None) -> Result:`,
			`def create(cls, plan: Optional[PlanInput] = None, *, recalc: bool = False, files: Optional[Files] = None, engine: Optional[Engine] = None) -> "Created[Document]":`,
			`return cls._create(None if plan is None else plan_bytes(plan, "xlsx"), (("--recalc", recalc),), files=files, engine=engine)`,
			`return Document.create(plan, recalc=recalc, files=files, engine=engine)`,
		},
	}
	for format, lines := range want {
		text := flat(generated(t, format+"/__init__.py"))
		for _, line := range lines {
			if !strings.Contains(text, line) {
				t.Errorf("%s has no %s", format, line)
			}
		}
	}
}

// TestErrorsModule holds errors.py to the contract's codes, in order.
func TestErrorsModule(t *testing.T) {
	want := []string{"UsageError", "IoError", "InvalidJsonError", "InvalidPlanError", "InvalidOperationError",
		"InvalidDocumentError", "StaleBaseError", "NotFoundError", "AmbiguousError", "RefusedInModeError",
		"UnreadableTargetError", "OperationFailedError", "InvalidOutputError", "InternalError"}
	var got []string
	for _, m := range regexp.MustCompile(`(?m)^class (\w+)\(EngineError\):$`).FindAllStringSubmatch(generated(t, "errors.py"), -1) {
		got = append(got, m[1])
	}
	if !slices.Equal(got, want) {
		t.Errorf("classes %q\nwant %q", got, want)
	}
	codes, err := ErrorCodes()
	if err != nil {
		t.Fatal(err)
	}
	wantCodes := []string{cli.CodeUsage, cli.CodeIO, cli.CodeInvalidJSON, cli.CodeInvalidPlan, cli.CodeInvalidOperation,
		cli.CodeInvalidDocument, cli.CodeStaleBase, cli.CodeNotFound, cli.CodeAmbiguous, cli.CodeRefusedInMode,
		cli.CodeUnreadableTarget, cli.CodeOperationFailed, cli.CodeInvalidOutput, cli.CodeInternal}
	if !slices.Equal(codes, wantCodes) {
		t.Errorf("codes %q\nwant %q", codes, wantCodes)
	}
	if _, err := errorsModule([]string{"a_b", "a.b"}); err == nil {
		t.Error("two codes with one class name are accepted")
	}
}

// TestCodesOf reads code constants from source, and refuses one whose
// value the syntax does not show.
func TestCodesOf(t *testing.T) {
	for _, tc := range []struct{ src, want string }{
		{`const ( CodeB = "b"; other = "x" ); const CodeA = "a"; var CodeV = "v"`, "b a"},
		{`const CodeA = other`, ""},
		{`const ( CodeA = iota; CodeB )`, ""},
		{`const other = "x"`, ""},
	} {
		file, err := parser.ParseFile(token.NewFileSet(), "x.go", "package x\n"+tc.src, 0)
		if err != nil {
			t.Fatal(err)
		}
		got, err := codesOf(file)
		if (err != nil) != (tc.want == "") || strings.Join(got, " ") != tc.want {
			t.Errorf("%s: %q, %v; want %q", tc.src, got, err, tc.want)
		}
	}
}

// TestSpec holds the data module to the topics and operation counts of
// the design and to the flags' facts.
func TestSpec(t *testing.T) {
	text := generated(t, "_spec.py")
	for _, want := range []string{
		`FORMATS: Tuple[str, ...] = ("docx", "pptx", "vsdx", "xlsx")`,
		"CONTRACT: int = 1\n",
		"TOPICS: Dict[str, Tuple[str, ...]] = {\n" +
			"    \"docx\": (\"html\", \"ops\", \"schema\"),\n" +
			"    \"pptx\": (\"html\", \"ops\"),\n" +
			"    \"vsdx\": (\"fonts\", \"html\", \"ops\"),\n" +
			"    \"xlsx\": (\"hazards\", \"ops\", \"values\"),\n}\n",
		`"ignore-case": {"value": "", "enum": (), "hidden": False, "required": False},`,
		`"clock": {"value": "rfc3339", "enum": (), "hidden": True, "required": False},`,
		`"page": {"value": "pageN", "enum": (), "hidden": False, "required": True},`,
	} {
		if !strings.Contains(text, want) {
			t.Errorf("_spec.py has no %s", want)
		}
	}
	_, ops, _ := strings.Cut(text, "\nOPS: ")
	for format, want := range map[string]int{"docx": 43, "pptx": 21, "vsdx": 19, "xlsx": 36} {
		_, list, _ := strings.Cut(ops, `"`+format+"\": (\n")
		list, _, _ = strings.Cut(list, "    ),\n")
		if got := strings.Count(list, "\n"); got != want {
			t.Errorf("%s has %d operations, want %d", format, got, want)
		}
	}
}

// TestBaseNames holds baseNames to the public names the hand-written
// base class defines.
func TestBaseNames(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	text, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(packageDir), "_document.py"))
	if err != nil {
		t.Fatal(err)
	}
	_, class, ok := strings.Cut(string(text), "\nclass Document:")
	if !ok {
		t.Fatal("_document.py has no class Document")
	}
	names := map[string]bool{}
	for _, m := range regexp.MustCompile(`(?m)^    (?:def )?([a-z]\w*)[:(]`).FindAllStringSubmatch(class, -1) {
		names[m[1]] = true
	}
	if got := slices.Sorted(maps.Keys(names)); !slices.Equal(got, baseNames) {
		t.Errorf("_document.Document defines %q; baseNames lists %q", got, baseNames)
	}
}

// TestFlagParam covers the flag table, and that a value it does not
// know fails.
func TestFlagParam(t *testing.T) {
	for _, tc := range []struct {
		flag cli.Flag
		want string
	}{
		{cli.Flag{Name: "ignore-case"}, "ignore_case: bool = False"},
		{cli.Flag{Name: "with", Value: "a|b", Enum: []string{"a", "b"}}, `with_: Optional[Literal["a", "b"]] = None`},
		{cli.Flag{Name: "limit", Value: "n"}, "limit: Optional[int] = None"},
		{cli.Flag{Name: "scale", Value: "n"}, "scale: Optional[float] = None"},
		{cli.Flag{Name: "count", Value: "n"}, ""},
		{cli.Flag{Name: "ids", Value: "ids"}, "ids: Optional[Union[str, Sequence[str]]] = None"},
		{cli.Flag{Name: "overlay", Value: "ids,sites,glue"}, "overlay: Optional[Union[str, Sequence[str]]] = None"},
		{cli.Flag{Name: "region", Value: "x,y,w,h"}, "region: Optional[Sequence[float]] = None"},
		{cli.Flag{Name: "slide", Value: "slideN"}, "slide: Optional[str] = None"},
		{cli.Flag{Name: "page", Value: "pageN", Required: true}, "page: Optional[str] = None"},
		{cli.Flag{Name: "master", Value: "masterN"}, "master: Optional[str] = None"},
		{cli.Flag{Name: "sheet", Value: "sheet:Name"}, "sheet: Optional[str] = None"},
		{cli.Flag{Name: "range", Value: "address"}, "range: Optional[str] = None"},
		{cli.Flag{Name: "against", Value: "original.docx"}, `against: Optional[Union["Document", Source]] = None`},
		{cli.Flag{Name: "against", Value: "original.pptx"}, ""},
		{cli.Flag{Name: "when", Value: "rfc3339"}, ""},
		{cli.Flag{Name: "a b"}, ""},
	} {
		p, err := flagParam("docx", tc.flag)
		if tc.want == "" {
			if err == nil {
				t.Errorf("%+v is accepted as %s", tc.flag, p.decl())
			}
			continue
		}
		if err != nil || p.decl() != tc.want {
			t.Errorf("%+v: %s, %v; want %s", tc.flag, p.decl(), err, tc.want)
		}
	}
}

// TestRefusedCommands holds the generator to failing on a command whose
// facts have no shape, or whose names would hide others.
func TestRefusedCommands(t *testing.T) {
	doc := []string{"file.docx"}
	out, dry := cli.OutFlag(), cli.Flag{Name: "dry-run"}
	for name, commands := range map[string][]*cli.Command{
		"unknown argument":        {{Name: "x", Args: []string{"file.docx", "thing"}, JSON: true}},
		"no document":             {{Name: "x", Args: []string{"query"}, JSON: true}},
		"optional beside another": {{Name: "x", Args: []string{"file.docx", "query"}, Optional: []string{"address"}, JSON: true}},
		"format without json":     {{Name: "x", Args: doc, JSON: true, Flags: []cli.Flag{{Name: "format", Value: "a|b", Enum: []string{"a", "b"}}}}},
		"format of a text":        {{Name: "x", Args: doc, Flags: []cli.Flag{{Name: "format", Value: "a|json", Enum: []string{"a", "json"}}}}},
		"apply by another name":   {{Name: "x", Args: []string{"file.docx", "plan.json|-"}, JSON: true, Flags: []cli.Flag{out, dry}}},
		"apply without out":       {{Name: "apply", Args: []string{"file.docx", "plan.json|-"}, JSON: true, Flags: []cli.Flag{dry}}},
		"create by another name":  {{Name: "x", NoDocument: true, Args: []string{"doc.html|-"}, JSON: true, Flags: []cli.Flag{out, dry}}},
		"create without dry run":  {{Name: "create", NoDocument: true, Args: []string{"doc.html|-"}, JSON: true, Flags: []cli.Flag{out}}},
		"a base-class name":       {{Name: "save", Args: doc, JSON: true}},
		"a name annotations use":  {{Name: "str", Args: doc, JSON: true}},
		"a name bodies use":       {{Name: "x", Args: []string{"file.docx", "other.docx"}, JSON: true, Flags: []cli.Flag{{Name: "Other"}}}},
		"a repeated parameter":    {{Name: "x", Args: []string{"file.docx", "query"}, JSON: true, Flags: []cli.Flag{{Name: "query"}}}},
		"two methods of one name": {{Name: "x", Args: doc}, {Name: "x-bytes", Args: doc, JSON: true}},
	} {
		for _, c := range commands {
			c.Summary = "do it"
		}
		if text, err := documentModule(tables.Format{Name: "docx", App: &cli.App{Tool: "docx", Commands: commands}}); err == nil {
			t.Errorf("%s: generated\n%s", name, text)
		}
	}
	hidden := &cli.App{Tool: "docx", Commands: []*cli.Command{{Name: "x", Args: []string{"thing"}, Hidden: true}}}
	if _, err := documentModule(tables.Format{Name: "docx", App: hidden}); err != nil {
		t.Errorf("a hidden command: %v", err)
	}
}

// TestDocstrings holds every docstring to reading as a library's: a
// sentence first, then the paragraph of its shape, and what the command
// does once per command, referred to by the dry runs and the
// module-level functions.
func TestDocstrings(t *testing.T) {
	shapes := map[string]bool{}
	formats, err := sdkwords.Translate(Words, tables.Formats())
	if err != nil {
		t.Fatal(err)
	}
	for _, f := range formats {
		var ms []method
		for _, c := range f.App.Commands {
			of, err := methods(f.Name, c)
			if err != nil {
				t.Fatal(err)
			}
			ms = append(ms, of...)
			own, err := of[0].docstring(of[0].see)
			if err != nil {
				t.Fatal(err)
			}
			if first, _, _ := strings.Cut(own, "\n"); !strings.EqualFold(first, c.Summary+".") {
				t.Errorf("%s %s starts with %q, not its summary %q", f.Name, c.Name, first, c.Summary)
			}
			if !strings.Contains(own+"\n\n", "\n\n"+c.Help+"\n\n") {
				t.Errorf("%s %s does not say what the command does", f.Name, c.Name)
			}
		}
		text := generated(t, f.Name+"/__init__.py")
		for _, m := range ms {
			doc, err := m.docstring(m.see)
			if err != nil {
				t.Fatal(err)
			}
			_, shape, _ := strings.Cut(m.call, ".")
			shapes[shape] = true
			first, rest, _ := strings.Cut(doc, "\n\n")
			if strings.HasPrefix(first, "usage:") || strings.Contains(first, "\n") || !strings.HasSuffix(first, ".") {
				t.Errorf("%s %s starts with %q", f.Name, m.name, first)
			}
			about, _, _ := strings.Cut(rest, "\n\n")
			if !strings.HasPrefix(flat(about), shapeDocs[shape]) {
				t.Errorf("%s %s has no paragraph of its shape %s: %q", f.Name, m.name, shape, about)
			}
			for _, p := range []param{filesParam, engineParam} {
				if has := slices.Contains(m.keywords, p); has != strings.Contains(flat(about), paramDocs[p.name]) {
					t.Errorf("%s %s: takes %s: %v, and its docstring says otherwise", f.Name, m.name, p.name, has)
				}
			}
			dry := strings.HasSuffix(m.name, "_dry_run")
			if dry != strings.HasSuffix(doc, "\n\nSee "+strings.TrimSuffix(m.name, "_dry_run")+".") {
				t.Errorf("%s %s: the help is repeated or missing", f.Name, m.name)
			}
			if !strings.Contains(text, `r"""`+first+"\n") {
				t.Errorf("%s/__init__.py has no docstring %q", f.Name, first)
			}
		}
		if strings.Contains(text, `r"""usage:`) {
			t.Errorf("%s/__init__.py has a docstring that starts with a usage line", f.Name)
		}
		if strings.Contains(text, "def create(") != strings.Contains(text, "\n    See Document.create.\n") {
			t.Errorf("%s/__init__.py: the module-level create does not refer to Document.create", f.Name)
		}
	}
	if got, want := slices.Sorted(maps.Keys(shapes)), slices.Sorted(maps.Keys(shapeDocs)); !slices.Equal(got, want) {
		t.Errorf("shapes in use %q; shapeDocs has %q", got, want)
	}
	if _, err := (method{call: "self._other"}).docstring(""); err == nil {
		t.Error("a shape with no paragraph is accepted")
	}
}

// TestWrap breaks lines between items only, under the first item.
func TestWrap(t *testing.T) {
	long := strings.Repeat("x", 60)
	if got, want := wrap("f(", []string{long, long, "y"}, ")"), "f("+long+",\n  "+long+", y)\n"; got != want {
		t.Errorf("got\n%swant\n%s", got, want)
	}
	if got := wrap("f(", nil, ")"); got != "f()\n" {
		t.Errorf("no items: %q", got)
	}
}
