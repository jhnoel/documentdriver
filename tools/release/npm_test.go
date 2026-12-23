package main

import (
	"bytes"
	"encoding/json"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/repo"
)

// testNpmFiles returns the npm packages of a release with stand-ins for
// the programs.
func testNpmFiles(t *testing.T) map[string][]byte {
	t.Helper()
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	pkg, err := readPackage(root)
	if err != nil {
		t.Fatal(err)
	}
	bins := map[string][]byte{}
	for _, target := range targets {
		bins[npmPlatform(target)] = []byte("program " + npmPlatform(target))
	}
	files, err := npmFiles(root, "1.2.3-rc1", bins, []byte("\x00asm"), pkg.Licenses)
	if err != nil {
		t.Fatal(err)
	}
	return files
}

// TestNpmPackages checks that a release's npm packages verify, are the
// same bytes each time, and that one changed or misnamed is refused.
func TestNpmPackages(t *testing.T) {
	files, again := testNpmFiles(t), testNpmFiles(t)
	names := npmPackages()
	if len(files) != len(names) || names[len(names)-1] != "documentdriver" {
		t.Fatalf("got %d files for the packages %v", len(files), names)
	}
	for _, pkg := range names {
		file := npmName(pkg, "1.2.3-rc1")
		if err := verifyNpm(files[file], pkg, "1.2.3-rc1"); err != nil {
			t.Errorf("%s: %v", file, err)
		}
		if !bytes.Equal(files[file], again[file]) {
			t.Errorf("%s: two builds differ", file)
		}
		if err := verifyNpm(files[file], pkg, "1.2.4"); err == nil {
			t.Errorf("%s: another version passed", file)
		}
	}
	for i, want := range []string{`"libc": ["glibc"]`, "", `"libc": ["musl"]`, "", ""} {
		m := string(npmBinaryManifest("1.2.3", targets[i]))
		if !json.Valid([]byte(m)) || !strings.Contains(m, want) || (targets[i].GOOS != "linux" && strings.Contains(m, "libc")) {
			t.Errorf("%s: manifest %s", npmPlatform(targets[i]), m)
		}
	}
	bare, err := makeTarball([]wheelFile{{Name: "package.json", Data: npmBinaryManifest("1.2.3", targets[0])}})
	if err != nil {
		t.Fatal(err)
	}
	if err := verifyNpm(bare, npmPackages()[0], "1.2.3"); err == nil || !strings.Contains(err.Error(), "executable") {
		t.Errorf("a package with no program: got %v", err)
	}
}

// TestNpmLicences checks that verifyNpm refuses a package that lacks any
// one of the licence files.
func TestNpmLicences(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	pkg, err := readPackage(root)
	if err != nil {
		t.Fatal(err)
	}
	name := npmPackages()[0]
	for i, l := range pkg.Licenses {
		files := []wheelFile{
			{Name: "package.json", Data: npmBinaryManifest("1.2.3", targets[0])},
			{Name: "README.md", Data: []byte("x")},
			{Name: "bin/documentdriver", Data: []byte("x"), Exec: true},
		}
		for j, other := range pkg.Licenses {
			if j != i {
				files = append(files, wheelFile{Name: "licenses/" + other.Name, Data: other.Data})
			}
		}
		tgz, err := makeTarball(files)
		if err != nil {
			t.Fatal(err)
		}
		if err := verifyNpm(tgz, name, "1.2.3"); err == nil || !strings.Contains(err.Error(), l.Name) {
			t.Errorf("a package without %s: got %v, want an error naming it", l.Name, err)
		}
	}
}

// TestVerifyWasm checks that a WebAssembly package without its program,
// without a font it names, or with one it does not name is refused.
func TestVerifyWasm(t *testing.T) {
	const module, font = "\x00asm", "\x00\x01\x00\x00"
	const names = `export default { "A.ttf": new URL("./fonts/A.ttf", import.meta.url) };`
	for _, c := range []struct {
		name, want string
		files      map[string]string
	}{
		{"whole", "", map[string]string{"documentdriver.wasm": module, "fonts.js": names, "fonts/A.ttf": font}},
		{"no program", "no WebAssembly module", map[string]string{"fonts.js": names, "fonts/A.ttf": font}},
		{"no font", "fonts/A.ttf", map[string]string{"documentdriver.wasm": module, "fonts.js": names}},
		{"a page for a font", "fonts/A.ttf", map[string]string{"documentdriver.wasm": module, "fonts.js": names, "fonts/A.ttf": "<html>"}},
		{"a font not named", "fonts/B.ttf", map[string]string{"documentdriver.wasm": module, "fonts.js": names, "fonts/A.ttf": font, "fonts/B.ttf": font}},
		{"no names", "names no font", map[string]string{"documentdriver.wasm": module}},
	} {
		err := verifyWasm(c.files)
		if (err == nil) != (c.want == "") || err != nil && !strings.Contains(err.Error(), c.want) {
			t.Errorf("%s: got %v, want %q", c.name, err, c.want)
		}
	}
}

// TestNpmDependencies checks that the SDK's manifest names every package
// that carries the program, so a new target cannot be left out.
func TestNpmDependencies(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	files, err := readNpmSource(root+"/"+npmSource, "1.2.3")
	if err != nil {
		t.Fatal(err)
	}
	for _, f := range files {
		if f.Name != "package.json" {
			continue
		}
		for _, pkg := range npmPackages()[:len(npmPackages())-1] {
			if !strings.Contains(string(f.Data), `"`+pkg+`": "1.2.3"`) {
				t.Errorf("package.json does not depend on %s at the release's version", pkg)
			}
		}
	}
}
