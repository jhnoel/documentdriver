package main

import (
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"
)

// npmFontSource is the directory, relative to the repository root, of the
// fonts that @documentdriver/wasm carries beside the program.
const npmFontSource = "crates/render_fonts/fonts"

// buildWasm compiles the WebAssembly program with tools/build-wasm.sh, in
// the empty directory dir, and returns it.
func buildWasm(root, version, dir string) ([]byte, error) {
	out := filepath.Join(dir, "documentdriver.wasm")
	c := exec.Command(filepath.Join(root, "tools", "build-wasm.sh"), out) //nolint:gosec // G204: the repository's own script and a path made here
	c.Env = append(os.Environ(), "DOCUMENTDRIVER_VERSION="+version, "CARGO_TARGET_DIR="+filepath.Join(dir, "target"))
	c.Stdout, c.Stderr = os.Stderr, os.Stderr
	if err := c.Run(); err != nil {
		return nil, fmt.Errorf("build documentdriver.wasm: %w", err)
	}
	b, err := os.ReadFile(out) //nolint:gosec // G304: the build just made
	if err != nil {
		return nil, fmt.Errorf("read documentdriver.wasm: %w", err)
	}
	return b, nil
}

// wasmFiles returns what @documentdriver/wasm holds beside its sources: the
// program and the fonts.
func wasmFiles(root string, wasm []byte) ([]wheelFile, error) {
	files := []wheelFile{{Name: "documentdriver.wasm", Data: wasm}}
	paths, err := filepath.Glob(filepath.Join(root, filepath.FromSlash(npmFontSource), "*.ttf"))
	if err != nil {
		return nil, fmt.Errorf("list the fonts: %w", err)
	}
	for _, p := range paths {
		b, err := os.ReadFile(p) //nolint:gosec // G304: a font of the repository
		if err != nil {
			return nil, fmt.Errorf("read a font: %w", err)
		}
		files = append(files, wheelFile{Name: "fonts/" + filepath.Base(p), Data: b})
	}
	return files, nil
}

// fontURL is how fonts.js names a font of its package.
var fontURL = regexp.MustCompile(`new URL\("\./(fonts/[^"]+)"`)

// verifyWasm checks the program and the fonts of @documentdriver/wasm: the
// fonts are the ones fonts.js names, which a bundler would miss.
func verifyWasm(files map[string]string) error {
	if !strings.HasPrefix(files["documentdriver.wasm"], "\x00asm") {
		return errors.New("documentdriver.wasm is no WebAssembly module")
	}
	named := map[string]bool{}
	for _, m := range fontURL.FindAllStringSubmatch(files["fonts.js"], -1) {
		named[m[1]] = true
		if !strings.HasPrefix(files[m[1]], "\x00\x01\x00\x00") {
			return fmt.Errorf("%s, which fonts.js names, is missing or no font", m[1])
		}
	}
	if len(named) == 0 {
		return errors.New("fonts.js names no font")
	}
	for name := range files {
		if strings.HasPrefix(name, "fonts/") && !named[name] {
			return fmt.Errorf("fonts.js does not name %s", name)
		}
	}
	return nil
}
