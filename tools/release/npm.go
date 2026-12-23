package main

import (
	"archive/tar"
	"bytes"
	"cmp"
	"compress/gzip"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path"
	"path/filepath"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// The directories, relative to the repository root, of the npm packages
// that are sources: the SDK and the WebAssembly build's.
const (
	npmSource     = "packaging/js/documentdriver"
	npmWasmSource = "packaging/js/wasm"
)

// npmScope holds the packages that carry the program.
const npmScope = "@documentdriver/"

// npmPlaceholder is the version in the sources' package.json, of the
// package and of the ones it depends on.
const npmPlaceholder = `"0.0.0"`

// npmVersionFile is the SDK's module that holds its version.
const npmVersionFile = "lib/version.js"

// npmArch are Node's names of the architectures of targets.
var npmArch = map[string]string{"amd64": "x64", "arm64": "arm64"}

// npmPlatform is Node's name of a target, as in linux-x64, with the C
// library of the static programs: linux-x64-musl.
func npmPlatform(t target) string {
	name := t.GOOS + "-" + npmArch[t.GOARCH]
	if t.Libc != "" {
		name += "-" + t.Libc
	}
	return name
}

// npmName is the release file name of the npm package pkg, as npm pack
// spells it: @documentdriver/wasm is documentdriver-wasm-0.1.0.tgz.
func npmName(pkg, version string) string {
	return strings.ReplaceAll(strings.TrimPrefix(pkg, "@"), "/", "-") + "-" + version + ".tgz"
}

// npmPackages returns the names of a release's npm packages, those the
// SDK depends on first: the order to publish them in.
func npmPackages() []string {
	var out []string
	for _, t := range targets {
		out = append(out, npmScope+npmPlatform(t))
	}
	return append(out, npmScope+"wasm", cli.ProgramName)
}

// npmFiles returns the npm packages of a release by file name. bins are
// the programs by npmPlatform, wasm the WebAssembly build.
func npmFiles(root, version string, bins map[string][]byte, wasm []byte, licenses []wheelFile) (map[string][]byte, error) {
	out := map[string][]byte{}
	add := func(pkg string, files []wheelFile) error {
		for _, l := range licenses {
			files = append(files, wheelFile{Name: "licenses/" + l.Name, Data: l.Data})
		}
		tgz, err := makeTarball(files)
		if err != nil {
			return fmt.Errorf("npm package %s: %w", pkg, err)
		}
		out[npmName(pkg, version)] = tgz
		return nil
	}
	for _, t := range targets {
		p := npmPlatform(t)
		if len(bins[p]) == 0 {
			return nil, fmt.Errorf("no program for %s", p)
		}
		if err := add(npmScope+p, []wheelFile{
			{Name: "package.json", Data: npmBinaryManifest(version, t)},
			{Name: "README.md", Data: []byte("The " + cli.ProgramName + " program for " + p + ". Install [" + cli.ProgramName + "](https://www.npmjs.com/package/" + cli.ProgramName + "), which depends on it.\n")},
			{Name: "bin/" + cli.ProgramName, Data: bins[p], Exec: true},
		}); err != nil {
			return nil, err
		}
	}
	module, err := wasmFiles(root, wasm)
	if err != nil {
		return nil, err
	}
	for _, src := range []struct {
		pkg, dir string
		more     []wheelFile
	}{
		{npmScope + "wasm", npmWasmSource, module},
		{cli.ProgramName, npmSource, nil},
	} {
		files, err := readNpmSource(filepath.Join(root, filepath.FromSlash(src.dir)), version)
		if err != nil {
			return nil, err
		}
		if err := add(src.pkg, append(files, src.more...)); err != nil {
			return nil, err
		}
	}
	return out, nil
}

// npmBinaryManifest is the package.json of a package that carries the
// program for t; npm skips it on another platform. Of the two for Linux,
// an npm that knows libc takes the one for the system's C library; an older
// one takes both, and the SDK chooses (lib/host-node.js). preferUnplugged
// has Yarn unpack it: a program cannot run from inside a zip.
func npmBinaryManifest(version string, t target) []byte {
	libc := ""
	if t.GOOS == "linux" {
		libc = fmt.Sprintf(",\n  \"libc\": [%q]", cmp.Or(t.Libc, "glibc"))
	}
	return fmt.Appendf(nil, `{
  "name": %q,
  "version": %q,
  "description": %q,
  "license": %q,
  "repository": { "type": "git", "url": "git+%s.git" },
  "publishConfig": { "access": "public" },
  "preferUnplugged": true,
  "os": [%q],
  "cpu": [%q]%s
}
`, npmScope+npmPlatform(t), version, "The documentdriver program for "+npmPlatform(t)+".", licenseExpression, projectURL, t.GOOS, npmArch[t.GOARCH], libc)
}

// readNpmSource reads the files of a source package, with the release's
// version in its package.json and version module, and the licence and
// the repository in the first.
func readNpmSource(dir, version string) ([]wheelFile, error) {
	var files []wheelFile
	err := filepath.WalkDir(dir, func(p string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() || d.Name() == ".DS_Store" {
			return err
		}
		b, err := os.ReadFile(p) //nolint:gosec // G304: a file of the repository's own package source
		if err != nil {
			return err
		}
		rel, err := filepath.Rel(dir, p)
		if err != nil {
			return err
		}
		if filepath.ToSlash(rel) == npmVersionFile {
			b = bytes.ReplaceAll(b, []byte(npmPlaceholder), []byte(`"`+version+`"`))
		}
		if rel == "package.json" {
			text := strings.ReplaceAll(string(b), npmPlaceholder, `"`+version+`"`)
			b = []byte(strings.Replace(text, "  \"type\": ", fmt.Sprintf("  \"license\": %q,\n  \"repository\": { \"type\": \"git\", \"url\": \"git+%s.git\" },\n  \"type\": ", licenseExpression, projectURL), 1))
		}
		files = append(files, wheelFile{Name: filepath.ToSlash(rel), Data: b})
		return nil
	})
	if err != nil {
		return nil, fmt.Errorf("read the npm package %s: %w", dir, err)
	}
	return files, nil
}

// makeTarball packs files as npm does, under package/. The bytes are a
// function of the files: sorted entries, one fixed time, fixed modes.
func makeTarball(files []wheelFile) ([]byte, error) {
	files = slices.Clone(files)
	slices.SortFunc(files, func(a, b wheelFile) int { return strings.Compare(a.Name, b.Name) })
	var buf bytes.Buffer
	gz, err := gzip.NewWriterLevel(&buf, gzip.BestCompression)
	if err != nil {
		return nil, err
	}
	tw := tar.NewWriter(gz)
	for _, f := range files {
		mode := int64(0o644)
		if f.Exec {
			mode = 0o755
		}
		h := &tar.Header{Typeflag: tar.TypeReg, Name: "package/" + f.Name, Mode: mode, Size: int64(len(f.Data)), ModTime: zipTime, Format: tar.FormatUSTAR}
		if err := tw.WriteHeader(h); err != nil {
			return nil, err
		}
		if _, err := tw.Write(f.Data); err != nil {
			return nil, err
		}
	}
	if err := errors.Join(tw.Close(), gz.Close()); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}

// npmTarballLimit bounds what verifyNpm unpacks of one package.
const npmTarballLimit = 256 << 20

// verifyNpm checks the npm package pkg: its manifest names it and the
// version, with no placeholder left, every module and type file its
// manifest or index can name is there, and the package that carries a
// program has it, executable.
func verifyNpm(tgz []byte, pkg, version string) error {
	gz, err := gzip.NewReader(bytes.NewReader(tgz))
	if err != nil {
		return err
	}
	files, modes := map[string]string{}, map[string]int64{}
	tr := tar.NewReader(io.LimitReader(gz, npmTarballLimit))
	for {
		h, err := tr.Next()
		if errors.Is(err, io.EOF) {
			break
		}
		if err != nil {
			return err
		}
		name, ok := strings.CutPrefix(h.Name, "package/")
		if !ok || h.Typeflag != tar.TypeReg || path.Clean(name) != name || strings.HasPrefix(name, "../") {
			return fmt.Errorf("the entry %q is no file under package/", h.Name)
		}
		b, err := io.ReadAll(tr)
		if err != nil {
			return err
		}
		files[name], modes[name] = string(b), h.Mode
	}
	manifest := files["package.json"]
	for _, want := range []string{fmt.Sprintf("\"name\": %q", pkg), fmt.Sprintf("\"version\": %q", version), "\"license\": "} {
		if !strings.Contains(manifest, want) {
			return fmt.Errorf("package.json has no %s", want)
		}
	}
	if strings.Contains(manifest, npmPlaceholder) {
		return errors.New("package.json still has the version " + npmPlaceholder)
	}
	want := []string{"README.md", "bin/" + cli.ProgramName}
	switch pkg {
	case npmScope + "wasm":
		want = []string{"index.js", "index.d.ts", "fonts.js", "fonts.d.ts"}
		if err := verifyWasm(files); err != nil {
			return err
		}
	case cli.ProgramName:
		want = append(want[:1], "index.js", "index.d.ts", "embed.js", "embed.d.ts", "lib/codes.d.ts")
		for _, f := range formatNames() {
			want = append(want, f+".js", f+".d.ts")
		}
		if !strings.Contains(files[npmVersionFile], `"`+version+`"`) {
			return fmt.Errorf("%s does not have the version", npmVersionFile)
		}
	default:
		if modes["bin/"+cli.ProgramName]&0o111 != 0o111 {
			return errors.New("the program is not executable")
		}
	}
	for _, l := range licenseFiles {
		want = append(want, "licenses/"+l.Name)
	}
	for _, name := range want {
		if files[name] == "" {
			return fmt.Errorf("it has no %s", name)
		}
	}
	return nil
}
