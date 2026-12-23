package main

import (
	"bytes"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"slices"

	"github.com/jhnoel/documentdriver/internal/cli"
	docxcli "github.com/jhnoel/documentdriver/internal/docx/cli"
	pptxcli "github.com/jhnoel/documentdriver/internal/pptx/cli"
	vsdxcli "github.com/jhnoel/documentdriver/internal/vsdx/cli"
	xlsxcli "github.com/jhnoel/documentdriver/internal/xlsx/cli"
)

// target is one platform a release builds for, with the wheel platform
// tags its binaries are packaged under, in fixed order. A wheel file
// name joins them with '.' (a PEP 425 compressed tag set), so one file
// per platform covers every tag in the set. The linux binaries are static
// (with glibc), so they need nothing from the system and the oldest tags
// fit: the linux wheels carry both the glibc (manylinux) and the musl
// (musllinux) tag for their architecture, the same binaries serving
// both.
type target struct {
	GOOS, GOARCH string
	WheelTags    []string
}

// targets are the platforms of a release, in output order.
var targets = []target{
	{"linux", "amd64", []string{"manylinux2014_x86_64", "musllinux_1_1_x86_64"}},
	{"linux", "arm64", []string{"manylinux2014_aarch64", "musllinux_1_1_aarch64"}},
	{"darwin", "arm64", []string{"macosx_11_0_arm64"}},
}

// apps are the program's formats, whose names and commands the Python
// package checks a caller's strings against.
var apps = []*cli.App{docxcli.App(""), pptxcli.App(""), vsdxcli.App(""), xlsxcli.App("")}

// formatNames returns the program's formats, sorted.
func formatNames() []string {
	var out []string
	for _, a := range apps {
		out = append(out, a.Tool)
	}
	slices.Sort(out)
	return out
}

// commandNames returns every command some format has, and help, sorted:
// what may follow the program's name when the format is left out.
func commandNames() []string {
	out := []string{"help"}
	for _, a := range apps {
		for _, c := range a.Commands {
			out = append(out, c.Name)
		}
	}
	slices.Sort(out)
	return slices.Compact(out)
}

// binaryName is the release file name of the program for a target:
// documentdriver-0.1.0-linux-amd64.
func binaryName(version string, t target) string {
	return cli.ProgramName + "-" + version + "-" + t.GOOS + "-" + t.GOARCH
}

// wasmTarget is the WebAssembly build. It has no wheel and no release
// file of its own.
var wasmTarget = target{GOOS: "wasip1", GOARCH: "wasm"}

// programName is the file name tools/rust-release.sh gives the program for
// a target: binaryName, and the WebAssembly build with its extension.
func programName(version string, t target) string {
	name := binaryName(version, t)
	if t.GOARCH == wasmTarget.GOARCH {
		name += ".wasm"
	}
	return name
}

// buildPrograms compiles the program for every target and the WebAssembly
// build, and glibc's source, into dir with tools/rust-release.sh, which makes them a function of
// the source, the version and the pinned compiler alone. The one for macOS
// needs Apple's linker, so without a Mac it builds nothing.
func buildPrograms(root, version, dir string) error {
	args := []string{version, dir}
	for _, t := range append(slices.Clone(targets), wasmTarget) {
		if t.GOOS == "darwin" && runtime.GOOS != t.GOOS {
			return errors.New("the program for macOS is built on a Mac: run the release there, or name the directory of all programs with -programs")
		}
		args = append(args, t.GOOS+"-"+t.GOARCH)
	}
	args = append(args, "glibc-source")
	c := exec.Command(filepath.Join(root, "tools", "rust-release.sh"), args...) //nolint:gosec // G204: the repository's own script, a validated version and a path made here
	c.Stdout, c.Stderr = os.Stderr, os.Stderr
	if err := c.Run(); err != nil {
		return fmt.Errorf("build the programs: %w", err)
	}
	return nil
}

// readProgram returns the program for t from the directory programs. It must
// not name the directories private, those of the machine that built it.
func readProgram(programs, version string, t target, private []string) ([]byte, error) {
	b, err := os.ReadFile(filepath.Join(programs, programName(version, t))) //nolint:gosec // G304: the directory the caller named or the build's own
	if err != nil {
		return nil, fmt.Errorf("the program for %s/%s: %w", t.GOOS, t.GOARCH, err)
	}
	if err := checkNoPaths(b, private); err != nil {
		return nil, fmt.Errorf("the program for %s/%s: %w", t.GOOS, t.GOARCH, err)
	}
	return b, nil
}

// privateDirs are the directories of this machine no program may name: the
// home directory, cargo's and the checkout.
func privateDirs(root string) ([]string, error) {
	home, err := os.UserHomeDir()
	if err != nil {
		return nil, fmt.Errorf("find the home directory: %w", err)
	}
	return []string{home, os.Getenv("CARGO_HOME"), root}, nil
}

// checkNoPaths fails when program names something below one of dirs: a
// panic message names its source file, which tells who built the program and
// makes it differ from one machine to the next.
func checkNoPaths(program []byte, dirs []string) error {
	for _, dir := range dirs {
		dir = filepath.Clean(dir)
		if dir == "." || dir == string(filepath.Separator) {
			continue // unset, or no directory that gives anything away
		}
		if bytes.Contains(program, []byte(dir+string(filepath.Separator))) {
			return fmt.Errorf("it names a path below %s", dir)
		}
	}
	return nil
}
