package main

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	docxcli "github.com/jhnoel/documentdriver/internal/docx/cli"
	pptxcli "github.com/jhnoel/documentdriver/internal/pptx/cli"
	vsdxcli "github.com/jhnoel/documentdriver/internal/vsdx/cli"
	xlsxcli "github.com/jhnoel/documentdriver/internal/xlsx/cli"
)

// target is one platform a release builds for, with the wheel platform
// tags its binaries are packaged under, in fixed order. A wheel file
// name joins them with '.' (a PEP 425 compressed tag set), so one file
// per platform covers every tag in the set. The binaries are static
// (no cgo), so they need nothing from the system and the oldest tags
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

// buildEnv is the environment of a release build: the caller's, with
// everything that changes the output pinned, so two builds of one commit
// give the same bytes whatever the shell has set.
func buildEnv(t target) []string {
	pinned := map[string]string{
		"CGO_ENABLED":  "0",
		"GOOS":         t.GOOS,
		"GOARCH":       t.GOARCH,
		"GOAMD64":      "v1",
		"GOARM64":      "v8.0",
		"GOFLAGS":      "",
		"GOEXPERIMENT": "",
	}
	var env []string
	for _, kv := range os.Environ() {
		k, _, _ := strings.Cut(kv, "=")
		if _, ok := pinned[k]; !ok {
			env = append(env, kv)
		}
	}
	for _, k := range []string{"CGO_ENABLED", "GOOS", "GOARCH", "GOAMD64", "GOARM64", "GOFLAGS", "GOEXPERIMENT"} {
		env = append(env, k+"="+pinned[k])
	}
	return env
}

// build compiles the program of the repository at root for t into out, with
// the version stamped into main.version. -trimpath, -buildvcs=false and an
// empty build id keep the binary a function of the source, the version and
// the Go toolchain alone: a checkout and a `git archive` of the same commit
// build the same bytes.
func build(root, version string, t target, out string) error {
	ldflags := "-s -w -buildid= -X main.version=" + version
	c := exec.Command("go", "build", "-trimpath", "-buildvcs=false", "-ldflags", ldflags, "-o", out, "./cmd/"+cli.ProgramName) //nolint:gosec // G204: go with fixed arguments and a validated version
	c.Dir = root
	c.Env = buildEnv(t)
	c.Stdout = os.Stderr
	c.Stderr = os.Stderr
	if err := c.Run(); err != nil {
		return fmt.Errorf("build %s for %s/%s: %w", cli.ProgramName, t.GOOS, t.GOARCH, err)
	}
	return nil
}

// wasmTarget is the WebAssembly build. It has no wheel and no release
// file of its own.
var wasmTarget = target{GOOS: "wasip1", GOARCH: "wasm"}

// makeProgram puts the program for t at out: compiled from the Go sources,
// or, when programs names a directory, the one tools/rust-release.sh put
// there.
func makeProgram(root, version, programs string, t target, out string) error {
	if programs == "" {
		return build(root, version, t, out)
	}
	name := binaryName(version, t)
	if t.GOARCH == wasmTarget.GOARCH {
		name += ".wasm"
	}
	b, err := os.ReadFile(filepath.Join(programs, name)) //nolint:gosec // G304: the directory the caller named
	if err != nil {
		return fmt.Errorf("the program for %s/%s: %w", t.GOOS, t.GOARCH, err)
	}
	if err := os.WriteFile(out, b, 0o755); err != nil { //nolint:gosec // G306: a program others run
		return fmt.Errorf("write %s: %w", out, err)
	}
	return nil
}
