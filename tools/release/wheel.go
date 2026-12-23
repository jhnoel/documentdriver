package main

import (
	"archive/zip"
	"bytes"
	"compress/flate"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"fmt"
	"hash/crc32"
	"io/fs"
	"maps"
	"os"
	"path"
	"path/filepath"
	"slices"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// distName is the distribution (and import package) name of the wheel.
const distName = "documentdriver"

// pythonSource is the directory, relative to the repository root, holding
// the import package that goes into every wheel.
const pythonSource = "packaging/python/" + distName

// licenseFile is the repository's license, carried in every wheel's
// .dist-info/licenses (PEP 639) and named by METADATA's License-File.
const licenseFile = "LICENSE"

// licenseFiles are the licence files every wheel carries in
// .dist-info/licenses, each named by a License-File line: the
// repository's license, the licences and provenance of the fonts
// the vsdx binary embeds (internal/render/fonts), and the notices of what
// a Rust build contains (checkNotices), at their source path and their
// name in the wheel. The npm packages carry them in licenses/.
var licenseFiles = []struct{ Source, Name string }{
	{licenseFile, licenseFile},
	{"internal/render/fonts/OFL.txt", "fonts/OFL.txt"},
	{"internal/render/fonts/LICENSE-DejaVu.txt", "fonts/LICENSE-DejaVu.txt"},
	{"internal/render/fonts/PROVENANCE.md", "fonts/PROVENANCE.md"},
	{"crates/gostd/LICENSE-GO", "go/LICENSE"},
	{noticeSource + "/linux/GCC-exception-3.1.txt", "linux/GCC-exception-3.1.txt"},
	{noticeSource + "/linux/GPL-3.0.txt", "linux/GPL-3.0.txt"},
	{noticeSource + "/linux/LGPL-2.1.txt", "linux/LGPL-2.1.txt"},
	{noticeSource + "/linux/NOTICE.md", "linux/NOTICE.md"},
	{noticeSource + "/linux/glibc-LICENSES.txt", "linux/glibc-LICENSES.txt"},
	{noticeSource + "/rust/1.97.0/COPYRIGHT-library.html", "rust/1.97.0/COPYRIGHT-library.html"},
	{noticeSource + "/rust/1.97.0/Unicode-3.0.txt", "rust/1.97.0/Unicode-3.0.txt"},
	{noticeSource + "/rust/1.97.0/addr2line-0.25.1.txt", "rust/1.97.0/addr2line-0.25.1.txt"},
	{noticeSource + "/rust/1.97.0/adler2-2.0.1.txt", "rust/1.97.0/adler2-2.0.1.txt"},
	{noticeSource + "/rust/1.97.0/compiler-builtins.txt", "rust/1.97.0/compiler-builtins.txt"},
	{noticeSource + "/rust/1.97.0/libunwind.txt", "rust/1.97.0/libunwind.txt"},
	{noticeSource + "/rust/1.97.0/memchr-2.7.6.txt", "rust/1.97.0/memchr-2.7.6.txt"},
	{noticeSource + "/rust/1.97.0/miniz_oxide-0.8.9.txt", "rust/1.97.0/miniz_oxide-0.8.9.txt"},
	{noticeSource + "/rust/1.97.0/musl.txt", "rust/1.97.0/musl.txt"},
	{noticeSource + "/rust/1.97.0/object-0.37.3.txt", "rust/1.97.0/object-0.37.3.txt"},
	{noticeSource + "/rust/1.97.0/wasi-libc-MIT.txt", "rust/1.97.0/wasi-libc-MIT.txt"},
	{noticeSource + "/rust/1.97.0/wasi-libc-cloudlibc.txt", "rust/1.97.0/wasi-libc-cloudlibc.txt"},
	{noticeSource + "/rust/1.97.0/wasi-libc.txt", "rust/1.97.0/wasi-libc.txt"},
	{noticeSource + "/rust/crates/adler2-2.0.1.txt", "rust/crates/adler2-2.0.1.txt"},
	{noticeSource + "/rust/crates/miniz_oxide-0.9.1.txt", "rust/crates/miniz_oxide-0.9.1.txt"},
}

// licenseExpression is the SPDX expression of everything a wheel
// carries: the tools (Apache-2.0) and the embedded fonts, Carlito and
// Liberation under the SIL Open Font License 1.1 and DejaVu Sans under
// the Bitstream Vera licence and, for its glyphs from the Arev fonts,
// the Arev licence, which has no SPDX identifier (LicenseRef-Arev,
// PEP 639); DejaVu's own changes are public domain. The rest is of the
// Rust builds: BSD-3-Clause for what follows Go's library
// (crates/gostd), MIT for the crates and musl, and in the standard library
// Zlib for foldhash, Unicode-3.0 for its character tables, BSD-2-Clause for
// wasi-libc's cloudlibc, and LLVM's licence for libunwind and the compiler's
// support functions; and, in the Linux programs, glibc under the LGPL and
// libgcc under the GPL with GCC's runtime exception.
const licenseExpression = "Apache-2.0 AND OFL-1.1 AND Bitstream-Vera AND LicenseRef-Arev AND MIT AND Zlib AND Unicode-3.0 AND BSD-2-Clause AND BSD-3-Clause AND Apache-2.0 WITH LLVM-exception AND LGPL-2.1-or-later AND GPL-3.0-or-later WITH GCC-exception-3.1"

// projectURL is the public source repository, the wheel's Project-URL.
const projectURL = "https://github.com/jhnoel/documentdriver"

// pyPackage is what every wheel carries besides the binaries: the import
// package sources and the licence files (licenseFiles, named as in the
// wheel's licenses directory).
type pyPackage struct {
	Files    []wheelFile
	Licenses []wheelFile
}

// zipTime is the modification time of every wheel entry: the earliest a
// zip can record, so the archive depends on its contents alone.
var zipTime = time.Date(1980, 1, 1, 0, 0, 0, 0, time.UTC)

// wheelFile is one file of a wheel.
type wheelFile struct {
	Name string // slash-separated path inside the wheel
	Data []byte
	Exec bool
}

// wheelName is the PEP 427 file name of the wheel for a platform tag
// set: the platform part joins the tags with '.', the PEP 425
// compressed tag set, so one file covers every tag.
func wheelName(pyVersion string, tags []string) string {
	return distName + "-" + pyVersion + "-py3-none-" + strings.Join(tags, ".") + ".whl"
}

// scriptsDir is the wheel's directory of installed programs: an
// installer copies what is under it into the environment's scripts
// directory (bin/ of a venv), which puts documentdriver on PATH for pip,
// uv tool install and uvx (the wheel spec's .data/scripts).
func scriptsDir(pyVersion string) string {
	return distName + "-" + pyVersion + ".data/scripts/"
}

// distInfo is the wheel's .dist-info directory.
func distInfo(pyVersion string) string {
	return distName + "-" + pyVersion + ".dist-info"
}

// recordHash is a RECORD hash: sha256= and the URL-safe base64 digest
// without padding (PEP 376, PEP 427).
func recordHash(b []byte) string {
	sum := sha256.Sum256(b)
	return "sha256=" + base64.RawURLEncoding.EncodeToString(sum[:])
}

// readPackage reads the import package sources under root/pythonSource,
// skipping caches and compiled files, and the licence files.
func readPackage(root string) (pyPackage, error) {
	dir := filepath.Join(root, filepath.FromSlash(pythonSource))
	var files []wheelFile
	err := filepath.WalkDir(dir, func(p string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() {
			if d.Name() == "__pycache__" {
				return filepath.SkipDir
			}
			return nil
		}
		if strings.HasSuffix(p, ".pyc") || d.Name() == "_digests.py" || d.Name() == ".DS_Store" {
			return nil
		}
		rel, err := filepath.Rel(dir, p)
		if err != nil {
			return err
		}
		b, err := os.ReadFile(p) //nolint:gosec // G304: a file of the repository's own package source
		if err != nil {
			return err
		}
		files = append(files, wheelFile{Name: distName + "/" + filepath.ToSlash(rel), Data: b})
		return nil
	})
	if err != nil {
		return pyPackage{}, fmt.Errorf("read the Python package %s: %w", pythonSource, err)
	}
	var licenses []wheelFile
	for _, l := range licenseFiles {
		b, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(l.Source))) //nolint:gosec // G304: the repository's own licence files
		if err != nil {
			return pyPackage{}, fmt.Errorf("read the licence file %s: %w", l.Source, err)
		}
		licenses = append(licenses, wheelFile{Name: l.Name, Data: b})
	}
	return pyPackage{Files: files, Licenses: licenses}, nil
}

// digestsModule is the generated documentdriver/_digests.py: the version,
// the SHA-256 of the bundled binary, which binary() checks, and the
// formats and commands run() checks its caller's strings against.
func digestsModule(pyVersion string, bins map[string][]byte) []byte {
	var b strings.Builder
	b.WriteString("# Generated by tools/release when the wheel was built; do not edit.\n")
	fmt.Fprintf(&b, "VERSION = %q\n", pyVersion)
	b.WriteString("DIGESTS = {\n")
	for _, name := range sortedKeys(bins) {
		sum := sha256.Sum256(bins[name])
		fmt.Fprintf(&b, "    %q: %q,\n", name, hex.EncodeToString(sum[:]))
	}
	b.WriteString("}\n")
	fmt.Fprintf(&b, "TOOLS = %s\n", pyStrings(formatNames()))
	fmt.Fprintf(&b, "COMMANDS = %s\n", pyStrings(commandNames()))
	return []byte(b.String())
}

// pyStrings returns names, plain words, as a Python list.
func pyStrings(names []string) string {
	quoted := make([]string, len(names))
	for i, n := range names {
		quoted[i] = strconv.Quote(n)
	}
	return "[" + strings.Join(quoted, ", ") + "]"
}

// licenseFileLines returns METADATA's License-File lines, one per
// licence file in licenseFiles order.
func licenseFileLines() string {
	var b strings.Builder
	for _, l := range licenseFiles {
		b.WriteString("License-File: " + l.Name + "\n")
	}
	return b.String()
}

// metadata is the core metadata file (METADATA) of the wheel, version
// 2.4 for License-Expression and License-File (PEP 639). The description
// is PyPI's project page.
func metadata(pyVersion string) []byte {
	names := joinNames(formatNames())
	return []byte("Metadata-Version: 2.4\n" +
		"Name: " + distName + "\n" +
		"Version: " + pyVersion + "\n" +
		"Summary: Read and edit Word, PowerPoint, Excel and Visio files from agents: one program for " + names + "\n" +
		"Keywords: docx,pptx,vsdx,xlsx,ooxml,office,agents\n" +
		"License-Expression: " + licenseExpression + "\n" +
		licenseFileLines() +
		"Project-URL: Source, " + projectURL + "\n" +
		"Project-URL: Contract, " + projectURL + "/blob/main/docs/contract.md\n" +
		"Project-URL: Releasing, " + projectURL + "/blob/main/RELEASING.md\n" +
		"Classifier: Development Status :: 3 - Alpha\n" +
		"Classifier: Intended Audience :: Developers\n" +
		"Classifier: Operating System :: MacOS\n" +
		"Classifier: Operating System :: POSIX :: Linux\n" +
		"Classifier: Programming Language :: Python :: 3\n" +
		"Classifier: Topic :: Office/Business\n" +
		"Classifier: Topic :: Text Processing :: Markup :: XML\n" +
		"Classifier: Typing :: Typed\n" +
		"Requires-Python: >=3.8\n" +
		"Description-Content-Type: text/markdown\n" +
		"\n" +
		"# documentdriver\n\n" +
		"Read, edit and create " + names + " documents from the command line\n" +
		"or from Python. One program with nothing to install beside it,\n" +
		"built for agents: each call prints one JSON result or one errors object,\n" +
		"an edit is a plan applied all or nothing, and everything it did not\n" +
		"target stays byte for byte. Wheels exist for macOS arm64 and linux\n" +
		"x86_64 and aarch64 (glibc and musl).\n\n" +
		"## Command line\n\n" +
		"```sh\nuv tool install documentdriver   # or: pip install documentdriver\n" +
		cli.Spell("docx", "find report.docx draft") + "\n" +
		cli.Spell("docx", "apply report.docx plan.json -o out.docx") + "\n" +
		"uvx " + cli.Spell("", "read deck.pptx") + "   # once, without installing\n" +
		"```\n\n" +
		"Installing puts the program on PATH; `python -m documentdriver` runs it\n" +
		"too. `" + cli.Spell("", "help") + "` lists the formats and their commands,\n" +
		"and `" + cli.Spell("docx", "help ops") + "` the operations a plan takes.\n\n" +
		"## Python\n\n" +
		"```python\nfrom documentdriver import docx\n\n" +
		"doc = docx.open(\"report.docx\")              # a path, bytes or a binary file object\n" +
		"plan = docx.Plan(change_mode=\"track\", author=\"Ada\", base=doc.base)\n" +
		"for m in doc.find(\"draft\")[\"matches\"]:\n" +
		"    plan.text_replace(at=m[\"id\"], select=\"draft\", with_=\"final\", all=True)\n" +
		"res = doc.apply(plan)                       # all or nothing; doc itself never changes\n" +
		"res.document.save(\"report-edited.docx\")\n```\n\n" +
		"`docx`, `pptx`, `vsdx` and `xlsx` each have a `Document` with one method\n" +
		"per command and a `Plan` with one method per operation, both typed.\n" +
		"Results are the program's JSON. A refusal raises the class of its error\n" +
		"code from `documentdriver.errors` (`NotFoundError`, `StaleBaseError`),\n" +
		"an `EngineError` with `code`, `path`, `message` and `hint`.\n\n" +
		"The low-level call takes the arguments of the command line:\n\n" +
		"```python\nimport documentdriver\n\n" +
		"with open(\"report.docx\", \"rb\") as f:\n" +
		"    files = {\"report.docx\": f.read()}\n\n" +
		"# Find a paragraph, then replace text in it as a tracked change.\n" +
		"found, _ = documentdriver.run(\"docx\", [\"find\", \"report.docx\", \"draft\"], files)\n" +
		"plan = {\"base\": found[\"base\"], \"change_mode\": \"track\", \"author\": \"Agent\", \"ops\": [\n" +
		"    {\"op\": \"text.replace\", \"at\": found[\"matches\"][0][\"id\"],\n" +
		"     \"select\": \"draft\", \"with\": \"final report\"}]}\n" +
		"result, edited = documentdriver.run(\"docx\", [\"apply\", \"report.docx\", \"-\", \"-o\", \"out.docx\"],\n" +
		"                                    files, stdin=plan, output=\"out.docx\")\n```\n\n" +
		"`run()` makes one call in a private directory and returns the parsed\n" +
		"result and the output file's bytes, or raises `EngineError` with the\n" +
		"contract's errors (`code`, `path`, `message`, `hint`).\n" +
		"`run(None, [\"read\", \"in.bin\"], ...)` takes the format from the document;\n" +
		"the result's `format` says which. `command(\"docx\")` returns the argv\n" +
		"prefix of one format's commands, to run the program yourself, after\n" +
		"checking it against the SHA-256 recorded when the wheel was built.\n\n" +
		"Commands, plans, results and errors: [the agent contract](" + projectURL + "/blob/main/docs/contract.md).\n")
}

// joinNames joins names as English prose: "a", "a and b", "a, b and c".
func joinNames(names []string) string {
	if len(names) <= 1 {
		return strings.Join(names, "")
	}
	return strings.Join(names[:len(names)-1], ", ") + " and " + names[len(names)-1]
}

// wheelMeta is the WHEEL file of a wheel for a platform tag set: one
// Tag line per expanded tag, in the order tags gives.
func wheelMeta(tags []string) []byte {
	var b strings.Builder
	b.WriteString("Wheel-Version: 1.0\n")
	b.WriteString("Generator: documentdriver tools/release\n")
	b.WriteString("Root-Is-Purelib: false\n")
	for _, tag := range tags {
		fmt.Fprintf(&b, "Tag: py3-none-%s\n", tag)
	}
	return []byte(b.String())
}

// makeWheel builds the wheel for one platform: the import package, the
// generated digests, the binaries under the scripts directory
// (scriptsDir), and the
// .dist-info files (the licence files under licenses/) with RECORD last. The bytes are a function of the
// inputs: sorted entries, one fixed time, fixed modes.
func makeWheel(pyVersion string, tags []string, pkg pyPackage, bins map[string][]byte) ([]byte, error) {
	files := append([]wheelFile(nil), pkg.Files...)
	files = append(files, wheelFile{Name: distName + "/_digests.py", Data: digestsModule(pyVersion, bins)})
	for _, name := range sortedKeys(bins) {
		files = append(files, wheelFile{Name: scriptsDir(pyVersion) + name, Data: bins[name], Exec: true})
	}
	sort.Slice(files, func(i, j int) bool { return files[i].Name < files[j].Name })
	info := distInfo(pyVersion)
	files = append(files,
		wheelFile{Name: info + "/METADATA", Data: metadata(pyVersion)},
		wheelFile{Name: info + "/WHEEL", Data: wheelMeta(tags)},
	)
	for _, l := range pkg.Licenses {
		files = append(files, wheelFile{Name: info + "/licenses/" + l.Name, Data: l.Data})
	}
	var record strings.Builder
	for _, f := range files {
		fmt.Fprintf(&record, "%s,%s,%d\n", f.Name, recordHash(f.Data), len(f.Data))
	}
	record.WriteString(info + "/RECORD,,\n")
	files = append(files, wheelFile{Name: info + "/RECORD", Data: []byte(record.String())})

	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	for _, f := range files {
		if path.Clean(f.Name) != f.Name || strings.HasPrefix(f.Name, "/") {
			return nil, fmt.Errorf("wheel entry %q is not a clean relative path", f.Name)
		}
		if err := writeEntry(zw, f); err != nil {
			return nil, fmt.Errorf("wheel entry %s: %w", f.Name, err)
		}
	}
	if err := zw.Close(); err != nil {
		return nil, fmt.Errorf("close the wheel: %w", err)
	}
	return buf.Bytes(), nil
}

// writeEntry adds one file to the wheel, deflated in advance so its
// local header carries the CRC-32 and both sizes. zip.Writer.CreateHeader
// streams and sets the data-descriptor flag, which PyPI rejects ("ZIP
// contains a data descriptor"); CreateRaw with the flag clear writes no
// descriptor.
func writeEntry(zw *zip.Writer, f wheelFile) error {
	var deflated bytes.Buffer
	fw, err := flate.NewWriter(&deflated, flate.DefaultCompression)
	if err != nil {
		return fmt.Errorf("deflate: %w", err)
	}
	if _, err := fw.Write(f.Data); err != nil {
		return fmt.Errorf("deflate: %w", err)
	}
	if err := fw.Close(); err != nil {
		return fmt.Errorf("deflate: %w", err)
	}
	h := &zip.FileHeader{
		Name:               f.Name,
		Method:             zip.Deflate,
		Modified:           zipTime,
		CRC32:              crc32.ChecksumIEEE(f.Data),
		CompressedSize64:   uint64(deflated.Len()), //nolint:gosec // G115: a buffer length is never negative
		UncompressedSize64: uint64(len(f.Data)),
	}
	mode := fs.FileMode(0o644)
	if f.Exec {
		mode = 0o755
	}
	h.SetMode(mode)
	w, err := zw.CreateRaw(h)
	if err != nil {
		return err
	}
	if _, err := w.Write(deflated.Bytes()); err != nil {
		return err
	}
	return nil
}

// sortedKeys returns the map keys in sorted order.
func sortedKeys[V any](m map[string]V) []string { return slices.Sorted(maps.Keys(m)) }
