package main

import (
	"archive/zip"
	"bytes"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/repo"
)

func TestPEP440(t *testing.T) {
	for in, want := range map[string]string{
		"0.1.0":      "0.1.0",
		"1.20.3":     "1.20.3",
		"0.1.0-dev":  "0.1.0.dev0",
		"0.1.0-dev4": "0.1.0.dev4",
		"0.1.0-a1":   "0.1.0a1",
		"0.1.0-b":    "0.1.0b0",
		"2.0.0-rc2":  "2.0.0rc2",
	} {
		got, err := pep440(in)
		if err != nil || got != want {
			t.Errorf("pep440(%q) = %q, %v; want %q", in, got, err, want)
		}
	}
	for _, bad := range []string{"", "1", "1.2", "v1.2.3", "01.2.3", "1.2.3-beta", "1.2.3-dev-1", "1.2.3+x", "1.2.3 ", `1.2.3"`} {
		if got, err := pep440(bad); err == nil {
			t.Errorf("pep440(%q) = %q, want an error", bad, got)
		}
	}
}

// rewriteWheel copies a wheel entry by entry, replacing the content of the
// entry named tamper (if any) with "tampered". streamed writes each entry
// with zip.Writer.CreateHeader, which adds data descriptors; otherwise
// it uses writeEntry, as makeWheel does.
func rewriteWheel(t *testing.T, whl []byte, tamper string, streamed bool) []byte {
	t.Helper()
	zr, err := zip.NewReader(bytes.NewReader(whl), int64(len(whl)))
	if err != nil {
		t.Fatal(err)
	}
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	for _, f := range zr.File {
		rc, err := f.Open()
		if err != nil {
			t.Fatal(err)
		}
		data, err := io.ReadAll(rc)
		if err != nil {
			t.Fatal(err)
		}
		if err := rc.Close(); err != nil {
			t.Fatal(err)
		}
		if f.Name == tamper {
			data = []byte("tampered")
		}
		if !streamed {
			if err := writeEntry(zw, wheelFile{Name: f.Name, Data: data, Exec: f.Mode()&0o111 != 0}); err != nil {
				t.Fatal(err)
			}
			continue
		}
		h := zip.FileHeader{Name: f.Name, Method: zip.Deflate, Modified: zipTime}
		h.SetMode(f.Mode())
		w, err := zw.CreateHeader(&h)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := w.Write(data); err != nil {
			t.Fatal(err)
		}
	}
	if err := zw.Close(); err != nil {
		t.Fatal(err)
	}
	return buf.Bytes()
}

func testPackage(t *testing.T) pyPackage {
	t.Helper()
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	pkg, err := readPackage(root)
	if err != nil {
		t.Fatal(err)
	}
	if len(pkg.Files) == 0 || pkg.Files[0].Name != distName+"/__init__.py" {
		t.Fatalf("package = %v, want documentdriver/__init__.py first", pkg.Files)
	}
	if len(pkg.Licenses) != len(licenseFiles) || !bytes.Contains(pkg.Licenses[0].Data, []byte("Apache License")) ||
		!bytes.Contains(pkg.Licenses[1].Data, []byte("SIL Open Font License")) || !bytes.Contains(pkg.Licenses[2].Data, []byte("Bitstream Vera")) {
		t.Fatalf("licences = %d files, want LICENSE (Apache), fonts/OFL.txt (OFL) and fonts/LICENSE-DejaVu.txt (Bitstream Vera) first", len(pkg.Licenses))
	}
	return pkg
}

// TestWheelReproducibleAndVerified builds a wheel from stand-in binaries
// twice, wants identical bytes, checks that verifyWheel accepts it, and
// that it rejects an entry whose content no longer matches RECORD.
func TestWheelReproducibleAndVerified(t *testing.T) {
	pkg := testPackage(t)
	bins := map[string][]byte{"documentdriver": []byte("the binary")}
	linux := []string{"manylinux2014_x86_64", "musllinux_1_1_x86_64"}
	if got, want := wheelName("1.2.3rc1", linux), "documentdriver-1.2.3rc1-py3-none-manylinux2014_x86_64.musllinux_1_1_x86_64.whl"; got != want {
		t.Errorf("wheelName = %q, want %q", got, want)
	}
	if got, want := string(wheelMeta(linux)), "Wheel-Version: 1.0\nGenerator: documentdriver tools/release\nRoot-Is-Purelib: false\nTag: py3-none-manylinux2014_x86_64\nTag: py3-none-musllinux_1_1_x86_64\n"; got != want {
		t.Errorf("wheelMeta = %q, want %q", got, want)
	}
	a, err := makeWheel("1.2.3rc1", linux, pkg, bins)
	if err != nil {
		t.Fatal(err)
	}
	b, err := makeWheel("1.2.3rc1", linux, pkg, bins)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(a, b) {
		t.Fatal("two builds of one wheel differ")
	}
	got, err := verifyWheel(a, "1.2.3rc1", linux)
	if err != nil {
		t.Fatal(err)
	}
	if string(got["documentdriver"]) != "the binary" || len(got) != 1 {
		t.Errorf("binaries = %q", got)
	}
	if _, err := verifyWheel(a, "1.2.3rc1", []string{"macosx_11_0_arm64"}); err == nil {
		t.Error("verifyWheel accepted the wrong platform tag")
	}
	if _, err := verifyWheel(a, "1.2.3rc1", []string{"manylinux2014_x86_64"}); err == nil {
		t.Error("verifyWheel accepted a WHEEL missing the musllinux tag")
	}
	// A wheel whose WHEEL lists only the manylinux tag must not verify
	// against the two-tag set.
	single, err := makeWheel("1.2.3rc1", []string{"manylinux2014_x86_64"}, pkg, bins)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := verifyWheel(single, "1.2.3rc1", linux); err == nil {
		t.Error("verifyWheel accepted a WHEEL missing one tag")
	}

	// One binary changed but RECORD kept.
	tampered := rewriteWheel(t, a, scriptsDir("1.2.3rc1")+"documentdriver", false)
	if _, err := verifyWheel(tampered, "1.2.3rc1", linux); err == nil || !strings.Contains(err.Error(), "scripts/documentdriver") {
		t.Errorf("verifyWheel on a tampered binary = %v, want a RECORD mismatch for scripts/documentdriver", err)
	}
	// The same entries written by streaming carry data descriptors.
	streamed := rewriteWheel(t, a, "", true)
	if _, err := verifyWheel(streamed, "1.2.3rc1", linux); err == nil || !strings.Contains(err.Error(), "data descriptor") {
		t.Errorf("verifyWheel on a streamed wheel = %v, want a data descriptor refusal", err)
	}
	if got := rewriteWheel(t, a, "", false); !bytes.Equal(got, a) {
		t.Error("rewriting a wheel entry by entry with writeEntry changed its bytes")
	}
}

// TestDigestsModule: the generated module names the one binary, the
// formats and every command, which the Python package checks against.
func TestDigestsModule(t *testing.T) {
	got := string(digestsModule("1.2.3", map[string][]byte{"documentdriver": []byte("x")}))
	want := `# Generated by tools/release when the wheel was built; do not edit.
VERSION = "1.2.3"
DIGESTS = {
    "documentdriver": "2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881",
}
TOOLS = ["docx", "pptx", "vsdx", "xlsx"]
COMMANDS = ["apply", "create", "diff", "find", "help", "media", "read", "render", "validate", "xml"]
`
	if got != want {
		t.Errorf("_digests.py:\n%s\nwant\n%s", got, want)
	}
}

// TestBuiltWheelRunsVersion builds a program for this machine with a
// stamped version (the Go one, which takes seconds and answers alike), packs it into the wheel for this platform, unpacks
// it, checks RECORD, and runs the binary's --version and help.
func TestBuiltWheelRunsVersion(t *testing.T) {
	if testing.Short() {
		t.Skip("builds the program")
	}
	var host *target
	for i := range targets {
		if targets[i].GOOS == runtime.GOOS && targets[i].GOARCH == runtime.GOARCH {
			host = &targets[i]
		}
	}
	if host == nil {
		t.Skipf("%s/%s is not a release platform", runtime.GOOS, runtime.GOARCH)
	}
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	const version = "0.0.1-dev7"
	dir := t.TempDir()
	p := filepath.Join(dir, "documentdriver")
	c := exec.Command("go", "build", "-ldflags", "-X main.version="+version, "-o", p, "./cmd/documentdriver") //nolint:gosec // G204: go with fixed arguments and a test's path
	c.Dir = root
	if b, err := c.CombinedOutput(); err != nil {
		t.Fatalf("%v: %s", err, b)
	}
	if err := runProgram(p, version); err != nil {
		t.Fatal(err)
	}
	b, err := os.ReadFile(p)
	if err != nil {
		t.Fatal(err)
	}
	bins := map[string][]byte{"documentdriver": b}
	whl, err := makeWheel("0.0.1.dev7", host.WheelTags, testPackage(t), bins)
	if err != nil {
		t.Fatal(err)
	}
	got, err := verifyWheel(whl, "0.0.1.dev7", host.WheelTags)
	if err != nil {
		t.Fatal(err)
	}
	if err := runWheelBinaries(got, dir, version); err != nil {
		t.Fatal(err)
	}
}

// TestWheelLicences checks that a wheel carries the tools' and the
// fonts' licence files under .dist-info/licenses with a License-File
// line each and the combined licence expression, and that verifyWheel
// refuses a wheel missing any one of them.
func TestWheelLicences(t *testing.T) {
	pkg := testPackage(t)
	bins := map[string][]byte{"documentdriver": []byte("the binary")}
	tags := []string{"macosx_11_0_arm64"}
	w, err := makeWheel("1.2.3", tags, pkg, bins)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := verifyWheel(w, "1.2.3", tags); err != nil {
		t.Fatalf("verifyWheel: %v", err)
	}
	meta := string(metadata("1.2.3"))
	for _, want := range []string{
		"License-Expression: Apache-2.0 AND OFL-1.1 AND Bitstream-Vera AND LicenseRef-Arev AND MIT AND Zlib AND Unicode-3.0 AND BSD-2-Clause AND BSD-3-Clause AND Apache-2.0 WITH LLVM-exception AND LGPL-2.1-or-later AND GPL-3.0-or-later WITH GCC-exception-3.1\n",
		"License-File: LICENSE\n", "License-File: fonts/OFL.txt\n", "License-File: fonts/LICENSE-DejaVu.txt\n", "License-File: fonts/PROVENANCE.md\n",
	} {
		if !strings.Contains(meta, want) {
			t.Errorf("METADATA lacks %q", want)
		}
	}
	for i := range pkg.Licenses {
		short := pkg
		short.Licenses = append(append([]wheelFile(nil), pkg.Licenses[:i]...), pkg.Licenses[i+1:]...)
		bad, err := makeWheel("1.2.3", tags, short, bins)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := verifyWheel(bad, "1.2.3", tags); err == nil || !strings.Contains(err.Error(), pkg.Licenses[i].Name) {
			t.Errorf("a wheel without %s: verifyWheel = %v, want an error naming it", pkg.Licenses[i].Name, err)
		}
	}
}

// TestWheelPackageFiles checks that verifyWheel refuses a wheel whose
// import package lacks py.typed or a generated module, or holds a file
// that is not Python, and that the description shows the SDK before run().
func TestWheelPackageFiles(t *testing.T) {
	pkg := testPackage(t)
	bins := map[string][]byte{"documentdriver": []byte("the binary")}
	tags := []string{"macosx_11_0_arm64"}
	verify := func(files []wheelFile) error {
		t.Helper()
		w, err := makeWheel("1.2.3", tags, pyPackage{Files: files, Licenses: pkg.Licenses}, bins)
		if err != nil {
			t.Fatal(err)
		}
		_, err = verifyWheel(w, "1.2.3", tags)
		return err
	}
	required, err := requiredPackageFiles()
	if err != nil {
		t.Fatal(err)
	}
	if !slices.Contains(required, "documentdriver/py.typed") {
		t.Errorf("required files %v lack documentdriver/py.typed", required)
	}
	for _, name := range required {
		short := slices.DeleteFunc(slices.Clone(pkg.Files), func(f wheelFile) bool { return f.Name == name })
		if err := verify(short); err == nil || !strings.Contains(err.Error(), name) {
			t.Errorf("a wheel without %s: verifyWheel = %v, want an error naming it", name, err)
		}
	}
	if err := verify(append(slices.Clone(pkg.Files), wheelFile{Name: "documentdriver/docx/_stub.pyi"})); err != nil {
		t.Errorf("a wheel with a type stub: %v", err)
	}
	for _, name := range []string{"documentdriver/notes.txt", "documentdriver/docx/py.typed", "documentdriver/x.pyc"} {
		if err := verify(append(slices.Clone(pkg.Files), wheelFile{Name: name})); err == nil || !strings.Contains(err.Error(), name) {
			t.Errorf("a wheel with %s: verifyWheel = %v, want an error naming it", name, err)
		}
	}
	meta := string(metadata("1.2.3"))
	if !strings.Contains(meta, "\nClassifier: Typing :: Typed\n") {
		t.Error("METADATA lacks Classifier: Typing :: Typed")
	}
	sdk, low := strings.Index(meta, "docx.open("), strings.Index(meta, "documentdriver.run(")
	if sdk < 0 || low < sdk {
		t.Errorf("the description shows the SDK at %d and run() at %d, want the SDK first", sdk, low)
	}
}

// TestReadProgram checks that the program of the directory is
// taken as it is, and one that is not there is an error.
func TestReadProgram(t *testing.T) {
	dir := t.TempDir()
	for _, c := range []struct {
		target target
		name   string
	}{
		{targets[0], "documentdriver-1.2.3-linux-amd64"},
		{wasmTarget, "documentdriver-1.2.3-wasip1-wasm.wasm"},
	} {
		if _, err := readProgram(dir, "1.2.3", c.target, nil); err == nil {
			t.Errorf("%s: want an error without the file", c.name)
		}
		if err := os.WriteFile(filepath.Join(dir, c.name), []byte(c.name), 0o600); err != nil {
			t.Fatal(err)
		}
		if got, err := readProgram(dir, "1.2.3", c.target, nil); err != nil || string(got) != c.name {
			t.Errorf("%s: got %q, %v", c.name, got, err)
		}
	}
}

// TestProgramNamesNoPrivatePath checks that a program that names a file of
// its builder is refused, and that only a path below a directory counts.
func TestProgramNamesNoPrivatePath(t *testing.T) {
	dir := t.TempDir()
	content := []byte("panicked at /builder/a b/.cargo/registry/lib.rs, /cargo/lib.rs, /roots.rs")
	if err := os.WriteFile(filepath.Join(dir, programName("1.2.3", targets[0])), content, 0o600); err != nil {
		t.Fatal(err)
	}
	for private, ok := range map[string]bool{
		"/builder/a b": false, "/builder/a b/": false, "/builder/a b/.cargo": false,
		"/builder/a": true, "/root": true, "/": true, "": true,
	} {
		if _, err := readProgram(dir, "1.2.3", targets[0], []string{private}); (err == nil) != ok {
			t.Errorf("%q: got %v", private, err)
		}
	}
	t.Setenv("HOME", "/builder/a b")
	t.Setenv("CARGO_HOME", "/elsewhere/cargo")
	private, err := privateDirs("/src/checkout")
	if err != nil || !slices.Equal(private, []string{"/builder/a b", "/elsewhere/cargo", "/src/checkout"}) {
		t.Errorf("got %q, %v", private, err)
	}
}

// TestStaleGlibcNotice: the notice of the C library must name the versions
// the build script links and the source files a release carries.
func TestStaleGlibcNotice(t *testing.T) {
	const script = `deb "$base/x/libc6-dev_2.31-1_$arch.deb" "$base/y/libgcc-9-dev_9.4-1_$arch.deb"`
	names := strings.Join(glibcSources, " /")
	if err := staleGlibcNotice(script+" /"+names, "2.31-1 9.4-1 "+names); err != nil {
		t.Errorf("a notice that names everything: %v", err)
	}
	for _, c := range []struct{ name, script, notice, want string }{
		{"another glibc", script + " /" + names, "2.30-1 9.4-1 " + names, "2.31-1"},
		{"no source", script + " /" + names, "2.31-1 9.4-1", glibcSources[0]},
		{"source not fetched", script, "2.31-1 9.4-1 " + names, glibcSources[0]},
		{"no packages", "", names, "names 0 packages"},
	} {
		if err := staleGlibcNotice(c.script, c.notice); err == nil || !strings.Contains(err.Error(), c.want) {
			t.Errorf("%s: error %v, want one with %q", c.name, err, c.want)
		}
	}
}
