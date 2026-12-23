// Command paritycases turns what the recorder saw into parity cases with
// goldens from the Go binary. record.sh builds and runs it.
package main

import (
	"archive/zip"
	"bufio"
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"flag"
	"fmt"
	"io"
	"io/fs"
	"maps"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"slices"
	"sort"
	"strings"
	"sync"
	"sync/atomic"
	"syscall"
	"time"

	"github.com/jhnoel/documentdriver/internal/ddrec"
	docxops "github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/opc"
	pptxops "github.com/jhnoel/documentdriver/internal/pptx/ops"
	vsdxops "github.com/jhnoel/documentdriver/internal/vsdx/ops"
	xlsxops "github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

const clock = "2020-01-02T03:04:05Z"

var (
	recDir  = flag.String("rec", "", "")
	outDir  = flag.String("out", "", "")
	bin     = flag.String("bin", "", "")
	evalDir = flag.String("eval", "", "")
	jobs    = flag.Int("jobs", 3, "")
	areas   = flag.String("areas", "docx,pptx,xlsx,vsdx,engine", "")
	subset  = flag.String("subset", "", "")
	only    = flag.String("only", "", "")
	sample  = flag.Int("sample", 0, "")
	budget  = flag.Int("budget", 1_300_000, "")
	formats = []string{"docx", "pptx", "xlsx", "vsdx"}
)

// Case is a case before its golden.
type Case struct {
	Args    []string
	Files   map[string]string // name -> sha or "dir"
	Stdin   string
	Soffice bool
	src     string
	hash    string
}

type golden struct {
	exit           int
	stdout, stderr string // hashes of written blobs
	outs           map[string]string
	timeout, crash bool
	dur            time.Duration
	rss            int64
	errText        string
}

// same reports whether two runs did the same.
func (g *golden) same(h *golden) bool {
	return g.exit == h.exit && g.stdout == h.stdout && g.stderr == h.stderr && maps.Equal(g.outs, h.outs)
}

// why names the first observable in which two runs differ.
func (g *golden) why(h *golden) string {
	switch {
	case g.exit != h.exit:
		return "exit code"
	case g.stderr != h.stderr:
		return "stderr"
	case g.stdout != h.stdout:
		return "stdout"
	}
	return "output file"
}

var blobs sync.Map // sha -> []byte, small in-memory additions

// blob keeps b in memory for a made-up case and returns its hash.
func blob(b []byte) string {
	s := sha256.Sum256(b)
	h := hex.EncodeToString(s[:])
	blobs.LoadOrStore(h, b)
	return h
}

// load returns a blob made up here or recorded.
func load(h string) []byte {
	if v, ok := blobs.Load(h); ok {
		return v.([]byte)
	}
	var b []byte
	err := os.ErrNotExist
	for _, d := range strings.Split(*recDir, ",") {
		if b, err = os.ReadFile(filepath.Join(d, "blobs", h[:2], h)); err == nil {
			return b
		}
	}
	panic(err)
}

// writeBlob stores b among the cases and returns its hash.
func writeBlob(b []byte) string {
	s := sha256.Sum256(b)
	h := hex.EncodeToString(s[:])
	p := filepath.Join(*outDir, "blobs", h[:2], h)
	if _, err := os.Stat(p); err == nil {
		return h
	}
	must(os.MkdirAll(filepath.Dir(p), 0o755))
	f, err := os.CreateTemp(filepath.Dir(p), "tmp")
	must(err)
	_, err = f.Write(b)
	must(err)
	must(f.Close())
	must(os.Chmod(f.Name(), 0o644))
	must(os.Rename(f.Name(), p))
	return h
}

// must panics on an error: a recording that cannot go on is void.
func must(err error) {
	if err != nil {
		panic(err)
	}
}

// active are the formats whose cases are made up; engine adds the
// program's own.
var (
	active []string
	engine bool
)

var scratchN atomic.Int64
var scratch string

// result is one run's observables; paths of the run's own directories are
// written {WORK} and {TMP}, as the replay tool writes them.
type result struct {
	exit           int
	stdout, stderr []byte
	outs           map[string][]byte
	timeout        bool
	dur            time.Duration
	rss            int64
}

// record runs c and stores what it did.
func record(c *Case) *golden {
	r := run(c)
	g := &golden{exit: r.exit, outs: map[string]string{}, timeout: r.timeout, dur: r.dur, rss: r.rss, errText: tail(r.stderr)}
	g.crash = r.exit < 0 || r.exit > 2 || bytes.Contains(r.stderr, []byte("goroutine ")) || r.rss > 1<<30
	if g.timeout || g.crash {
		return g
	}
	g.stdout, g.stderr = writeBlob(r.stdout), writeBlob(r.stderr)
	for n, b := range r.outs {
		g.outs[n] = writeBlob(b)
	}
	return g
}

// run runs c in a directory of its own.
func run(c *Case) *result {
	dir := filepath.Join(scratch, fmt.Sprint(scratchN.Add(1)))
	work, tmp := filepath.Join(dir, "work"), filepath.Join(dir, "tmp")
	must(os.MkdirAll(work, 0o755))
	must(os.MkdirAll(tmp, 0o755))
	defer os.RemoveAll(dir)
	for n, h := range c.Files {
		if h == "dir" {
			must(os.MkdirAll(filepath.Join(work, n), 0o755))
			continue
		}
		must(os.WriteFile(filepath.Join(work, n), load(h), 0o644))
	}
	limit := 20 * time.Second
	env := []string{"HOME=" + tmp, "TMPDIR=" + tmp, "TZ=UTC", "LC_ALL=C.UTF-8"}
	if c.Soffice {
		limit = 120 * time.Second
		env = append(env, "PATH=/usr/bin:/bin:/usr/local/bin")
	} else {
		env = append(env, "PATH=/nonexistent", "DD_SOFFICE=/nonexistent/soffice")
	}
	ctx, cancel := context.WithTimeout(context.Background(), limit)
	defer cancel()
	cmd := exec.CommandContext(ctx, *bin, c.Args...)
	cmd.Dir, cmd.Env = work, env
	var so, se bytes.Buffer
	cmd.Stdout, cmd.Stderr = &so, &se
	if c.Stdin != "" {
		cmd.Stdin = bytes.NewReader(load(c.Stdin))
	}
	start := ids.Default().Now()
	err := cmd.Run()
	clean := func(b []byte) []byte {
		b = bytes.ReplaceAll(b, []byte(work), []byte("{WORK}"))
		return bytes.ReplaceAll(b, []byte(tmp), []byte("{TMP}"))
	}
	g := &result{stdout: clean(so.Bytes()), stderr: clean(se.Bytes()), outs: map[string][]byte{}, dur: ids.Default().Now().Sub(start)}
	if ctx.Err() != nil {
		g.timeout = true
	}
	if cmd.ProcessState == nil {
		fmt.Println("cannot run", c.Args, err)
		g.timeout = true
		return g
	}
	g.exit = cmd.ProcessState.ExitCode()
	if u, ok := cmd.ProcessState.SysUsage().(*syscall.Rusage); ok {
		g.rss = u.Maxrss << 10 // kilobytes on Linux, bytes on macOS: an upper bound there
		if runtime.GOOS == "darwin" {
			g.rss = u.Maxrss
		}
	}
	must(filepath.WalkDir(work, func(p string, d fs.DirEntry, err error) error {
		must(err)
		if d.IsDir() {
			return nil
		}
		b, err := os.ReadFile(p)
		must(err)
		n, _ := filepath.Rel(work, p)
		if h, ok := c.Files[n]; ok && bytes.Equal(load(h), b) {
			return nil
		}
		g.outs[n] = b
		return nil
	}))
	return g
}

// esc escapes a value of a case file; a space at its end is an escape too, so
// that no line ends in white space.
func esc(s string) string {
	s = strings.NewReplacer("\\", "\\\\", "\n", "\\n", "\r", "\\r", "\t", "\\t").Replace(s)
	if t, ok := strings.CutSuffix(s, " "); ok {
		return t + "\\s"
	}
	return s
}

var opName = regexp.MustCompile(`^[a-z]+(\.[a-z_]+)+$`)

// opsOf returns the names of the known operations of the plan of c, each once.
func opsOf(c *Case) []string {
	h, ok := c.Files["plan.json"]
	if !ok {
		h = c.Stdin
	}
	if h == "" {
		return nil
	}
	var p struct {
		Ops []map[string]json.RawMessage `json:"ops"`
	}
	if json.Unmarshal(load(h), &p) != nil {
		return nil
	}
	var out []string
	for _, o := range p.Ops {
		var n string
		if json.Unmarshal(o["op"], &n) == nil && known[n] && !slices.Contains(out, n) {
			out = append(out, n)
		}
	}
	return out
}

var known = map[string]bool{}

// key is the text of c without its golden, which identifies it.
func (c *Case) key() string {
	var b strings.Builder
	for _, a := range c.Args {
		b.WriteString(strings.TrimSuffix("arg "+esc(a), " ") + "\n")
	}
	var names []string
	for n := range c.Files {
		names = append(names, n)
	}
	sort.Strings(names)
	for _, n := range names {
		if c.Files[n] == "dir" {
			b.WriteString("dir " + esc(n) + "\n")
		} else {
			b.WriteString("in " + c.Files[n] + " " + esc(n) + "\n")
		}
	}
	if c.Stdin != "" {
		b.WriteString("stdin " + c.Stdin + "\n")
	}
	if c.Soffice {
		b.WriteString("soffice\n")
	}
	return b.String()
}

// caseHash is the hash a case's id is cut from; it orders the cases.
func caseHash(c *Case) string {
	if c.hash == "" {
		s := sha256.Sum256([]byte(c.key()))
		c.hash = hex.EncodeToString(s[:])
	}
	return c.hash
}

// group is the directory of c: its format and command.
func group(c *Case) string {
	f, cmd := "program", "none"
	a := c.Args
	if len(a) > 0 && slices.Contains(formats, a[0]) {
		f, a = a[0], a[1:]
	}
	if len(a) > 0 {
		cmd = a[0]
	}
	if !regexp.MustCompile(`^-{0,2}[a-z]+$`).MatchString(cmd) || !slices.Contains([]string{"read", "find", "apply", "create", "xml", "diff", "validate", "render", "help", "media", "debug", "--version", "none"}, cmd) {
		cmd = "badcommand"
	}
	cmd = strings.TrimLeft(cmd, "-")
	if cmd == "render" || c.Soffice {
		return "render/" + f + "-" + cmd
	}
	return f + "/" + cmd
}

// localPath finds a path of the recording machine; such a case is left out.
var localPath = regexp.MustCompile(`/(?:home|Users|root|tmp|var/folders)/[A-Za-z0-9]`)

var cases []*Case
var have = map[string]bool{}
var perSrc = map[string]int{}

// add adds a case, unless it is already there.
func add(src string, stdin string, files map[string]string, args ...string) *Case {
	c := &Case{Args: args, Files: files, Stdin: stdin, src: src}
	if files == nil {
		c.Files = map[string]string{}
	}
	return addCase(c)
}

// addCase adds c, unless it is already there or names a local path.
func addCase(c *Case) *Case {
	for _, a := range c.Args {
		if len(a) > 100_000 {
			return nil
		}
	}
	for n, h := range c.Files {
		if (strings.HasSuffix(n, ".json") || strings.HasSuffix(n, ".html")) && h != "dir" && localPath.Match(load(h)) {
			return nil
		}
	}
	k := c.key()
	if localPath.MatchString(k) {
		return nil
	}
	if have[k] {
		return nil
	}
	have[k] = true
	perSrc[c.src]++
	cases = append(cases, c)
	return c
}

// hashOrder returns s in an order that depends only on its content and salt.
func hashOrder(s []string, salt string) []string {
	s = slices.Clone(s)
	key := func(x string) string { h := sha256.Sum256([]byte(salt + x)); return string(h[:]) }
	sort.Slice(s, func(i, j int) bool { return key(s[i]) < key(s[j]) })
	return s
}

// sequence is a small seeded generator (SplitMix64): the same choices on
// every machine and Go release.
type sequence struct{ state uint64 }

// Intn returns the next number, from 0 up to but not including n.
func (q *sequence) Intn(n int) int {
	q.state += 0x9e3779b97f4a7c15
	z := q.state
	z = (z ^ z>>30) * 0xbf58476d1ce4e5b9
	z = (z ^ z>>27) * 0x94d049bb133111eb
	return int((z ^ z>>31) % uint64(n)) //nolint:gosec // G115: below n
}

// Shuffle reorders n elements by swap.
func (q *sequence) Shuffle(n int, swap func(i, j int)) {
	for i := n - 1; i > 0; i-- {
		swap(i, q.Intn(i+1))
	}
}

// par calls f for 0 to n-1, -jobs at once.
func par(n int, f func(i int)) {
	var wg sync.WaitGroup
	var next atomic.Int64
	for range *jobs {
		wg.Go(func() {
			for {
				i := int(next.Add(1)) - 1
				if i >= n {
					return
				}
				f(i)
			}
		})
	}
	wg.Wait()
}

// uniq returns the distinct submatches of re in b, at most n.
func uniq(re *regexp.Regexp, b []byte, n int) []string {
	var out []string
	for _, m := range re.FindAllSubmatch(b, -1) {
		s := string(m[1])
		if !slices.Contains(out, s) {
			out = append(out, s)
			if len(out) == n {
				break
			}
		}
	}
	return out
}

// main records the goldens, or with -subset grows the committed set.
func main() {
	flag.Parse()
	if *subset != "" {
		choose()
		return
	}
	var err error
	for _, a := range strings.Split(*areas, ",") {
		if a == "engine" {
			engine = true
		} else {
			active = append(active, a)
		}
	}
	scratch, err = os.MkdirTemp(os.TempDir(), "paritycases")
	must(err)
	defer os.RemoveAll(scratch)
	for _, d := range docxops.Ops {
		known[d.Name] = true
	}
	for _, d := range pptxops.Ops {
		known[d.Name] = true
	}
	for _, d := range vsdxops.Ops {
		known[d.Name] = true
	}
	for _, d := range xlsxops.Ops {
		known[d.Name] = true
	}
	docs := map[string]map[string][]string{} // format -> test dir -> shas
	docFmt := map[string]string{}
	var plans, htmls []ddrec.Rec
	raw := 0
	dropped := map[string]int{}
	var files []string
	for _, d := range strings.Split(*recDir, ",") {
		f, err := filepath.Glob(filepath.Join(d, "rec-*.jsonl"))
		must(err)
		files = append(files, f...)
	}
	var recs []ddrec.Rec
	for _, f := range files {
		h, err := os.Open(f)
		must(err)
		sc := bufio.NewScanner(h)
		sc.Buffer(nil, 64<<20)
		for sc.Scan() {
			var r ddrec.Rec
			if json.Unmarshal(sc.Bytes(), &r) == nil {
				recs = append(recs, r)
			}
		}
		h.Close()
	}
	// Records of parallel packages come in a stable order.
	sortKey := make(map[string]ddrec.Rec, len(recs))
	for _, r := range recs {
		b, err := json.Marshal(r)
		must(err)
		sortKey[r.Test+"\x00"+string(b)] = r
	}
	recs = recs[:0]
	for _, k := range slices.Sorted(maps.Keys(sortKey)) {
		recs = append(recs, sortKey[k])
	}
	for _, r := range recs {
		switch r.K {
		case "cli":
			raw++
			if len(r.Args) == 0 {
				add("recorded", "", nil)
				continue
			}
			if slices.Contains([]string{"tool", "aa", "bb", "demo"}, r.Args[0]) {
				dropped["fake test formats"]++
				continue
			}
			bad := false
			for _, h := range r.Files {
				bad = bad || h == ""
			}
			if bad {
				dropped["input over 1 MiB"]++
				continue
			}
			c := &Case{Args: r.Args, Files: r.Files, src: "recorded"}
			if c.Files == nil {
				c.Files = map[string]string{}
			}
			seed(c)
			addCase(c)
		case "doc":
			f, ok := docFmt[r.Sha]
			if !ok {
				b := load(r.Sha)
				p := filepath.Join(scratch, "doc")
				must(os.WriteFile(p, b, 0o644))
				f, _ = opc.Recognise(p)
				if f == "" {
					f = "unknown"
				}
				docFmt[r.Sha] = f
			}
			if docs[f] == nil {
				docs[f] = map[string][]string{}
			}
			if !slices.Contains(docs[f][r.Test], r.Sha) {
				docs[f][r.Test] = append(docs[f][r.Test], r.Sha)
			}
		case "plan":
			if r.Sha != "" {
				plans = append(plans, r)
			}
		case "html":
			if r.Sha != "" {
				htmls = append(htmls, r)
			}
		case "lost":
			dropped["plan of Go values without a text form ("+r.Fmt+")"]++
		}
	}
	fmt.Println("recorded command lines:", raw)
	usedPlan := map[string]bool{}
	for _, c := range cases {
		if h := c.Files["plan.json"]; h != "" {
			usedPlan[h] = true
		}
	}
	// The richest small document of each format carries plans seen alone.
	carrier := map[string][]string{}
	freq := map[string]int{}
	for _, c := range cases {
		for _, f := range formats {
			if h := c.Files["in."+f]; h != "" && docFmt[h] == f && c.Args[1] == "apply" {
				freq[h]++
			}
		}
	}
	for h := range freq {
		carrier[docFmt[h]] = append(carrier[docFmt[h]], h)
	}
	for _, f := range formats {
		sort.Slice(carrier[f], func(i, j int) bool {
			a, b := carrier[f][i], carrier[f][j]
			if freq[a] != freq[b] {
				return freq[a] > freq[b]
			}
			return a < b
		})
		fmt.Println("carriers", f, len(carrier[f]))
	}
	// Beyond the cap, plans are chosen by hash.
	sort.SliceStable(plans, func(i, j int) bool { return plans[i].Sha < plans[j].Sha })
	alone := map[string]int{}
	for i, r := range plans {
		if usedPlan[r.Sha] || len(carrier[r.Fmt]) == 0 {
			continue
		}
		usedPlan[r.Sha] = true
		if alone[r.Fmt]++; alone[r.Fmt] > 1500 {
			continue
		}
		fs := map[string]string{"plan.json": r.Sha, "in." + r.Fmt: carrier[r.Fmt][i%min(3, len(carrier[r.Fmt]))]}
		for k, v := range r.Files {
			fs[k] = v
		}
		add("plan", "", fs, r.Fmt, "apply", "--clock", clock, "in."+r.Fmt, "plan.json", "-o", "out."+r.Fmt)
	}
	for _, r := range htmls {
		add("html", "", map[string]string{"doc.html": r.Sha}, "docx", "create", "doc.html", "-o", "out.docx")
	}
	synth(docs, carrier)

	capped := map[string]int{}
	sort.SliceStable(cases, func(i, j int) bool { return caseHash(cases[i]) < caseHash(cases[j]) })
	cases = slices.DeleteFunc(cases, func(c *Case) bool {
		if c.src != "recorded" {
			return false
		}
		g := group(c)
		capped[g]++
		return capped[g] > 5000
	})
	fmt.Println("cases by source:", perSrc)
	if *sample > 0 {
		cases = cases[:min(*sample, len(cases))]
	}
	fmt.Println("cases before goldens:", len(cases))
	golds := make([]*golden, len(cases))
	pass := func(second bool) {
		why := make([]string, len(cases))
		var n atomic.Int64
		par(len(cases), func(i int) {
			if second && golds[i] == nil {
				return
			}
			g := record(cases[i])
			switch {
			case g.crash:
				why[i] = "crash"
			case g.timeout:
				why[i] = "timeout"
			case !second:
				golds[i] = g
			case !g.same(golds[i]):
				why[i] = golds[i].why(g) + " varies"
			case g.dur > 6*time.Second && !cases[i].Soffice:
				why[i] = "slow"
			}
			if k := n.Add(1); k%5000 == 0 {
				fmt.Println("  ran", k)
			}
		})
		total, shown := map[string]int{}, map[string]int{}
		for i, w := range why {
			if w == "" {
				continue
			}
			golds[i] = nil
			w = group(cases[i]) + ": " + w
			total[w]++
			if shown[w]++; shown[w] <= 2 {
				fmt.Printf("  dropped %s: %q\n", w, cases[i].Args)
			}
			if strings.HasSuffix(w, "crash") || strings.HasSuffix(w, "timeout") || strings.HasSuffix(w, "slow") {
				// Kept beside the cases, never among them: the maintainer's to see.
				d := filepath.Join(*outDir+"-unusable", strings.ReplaceAll(w, ": ", "-"), fmt.Sprint(shown[w]))
				must(os.MkdirAll(d, 0o755))
				must(os.WriteFile(filepath.Join(d, "case"), []byte(cases[i].key()), 0o644))
				for n, h := range cases[i].Files {
					if h != "dir" {
						must(os.WriteFile(filepath.Join(d, n), load(h), 0o644))
					}
				}
			}
		}
		fmt.Println("dropped:", total)
	}
	pass(false)
	time.Sleep(1500 * time.Millisecond)
	pass(true)
	counts := map[string]int{}
	srcs := map[string]int{}
	exits := map[int]int{}
	var ids []string
	for i, c := range cases {
		g := golds[i]
		if g == nil {
			continue
		}
		k := c.key()
		grp := group(c)
		id := filepath.Join(grp, caseHash(c)[:12])
		var b strings.Builder
		b.WriteString(k)
		if ops := opsOf(c); len(ops) > 0 {
			b.WriteString("ops " + strings.Join(ops, " ") + "\n")
		}
		fmt.Fprintf(&b, "exit %d\nstdout %s\nstderr %s\n", g.exit, g.stdout, g.stderr)
		var names []string
		for n := range g.outs {
			names = append(names, n)
		}
		sort.Strings(names)
		for _, n := range names {
			b.WriteString("out " + g.outs[n] + " " + esc(n) + "\n")
		}
		for _, h := range c.Files {
			if h != "dir" {
				writeBlob(load(h))
			}
		}
		if c.Stdin != "" {
			writeBlob(load(c.Stdin))
		}
		p := filepath.Join(*outDir, id)
		must(os.MkdirAll(p, 0o755))
		must(os.WriteFile(filepath.Join(p, "case"), []byte(b.String()), 0o644))
		counts[grp]++
		srcs[c.src]++
		exits[g.exit]++
		ids = append(ids, id)
	}
	for _, k := range slices.Sorted(maps.Keys(counts)) {
		fmt.Printf("%-28s %6d\n", k, counts[k])
	}
	fmt.Println("total", len(ids), "by source", srcs, "exit codes", exits)
	fmt.Println("records not usable:", dropped)
	prune()
}

// prune removes the blobs no case names.
func prune() {
	used := map[string]bool{}
	hash := regexp.MustCompile(`[0-9a-f]{64}`)
	must(filepath.WalkDir(*outDir, func(p string, d fs.DirEntry, err error) error {
		must(err)
		if d.Name() == "case" {
			b, err := os.ReadFile(p)
			must(err)
			for _, h := range hash.FindAll(b, -1) {
				used[string(h)] = true
			}
		}
		return nil
	}))
	all, err := filepath.Glob(filepath.Join(*outDir, "blobs", "*", "*"))
	must(err)
	for _, p := range all {
		if !used[filepath.Base(p)] {
			must(os.Remove(p))
		}
	}
}

// choose adds to *subset (a directory that exists) the cases it lacks to
// cover every command, operation, flag and error code, or, when *only names
// a file of case ids, just those cases. It leaves out the blobs of written
// files (their hashes stay).
func choose() {
	type cand struct {
		id, text string
		blobs    []string
		size     int
		feats    []string
	}
	var cs []cand
	var named []string
	if *only != "" {
		b, err := os.ReadFile(*only)
		must(err)
		named = strings.Fields(string(b))
	}
	size := map[string]int{}
	must(filepath.WalkDir(*outDir, func(p string, d fs.DirEntry, err error) error {
		must(err)
		if d.Name() != "case" {
			return nil
		}
		b, err := os.ReadFile(p)
		must(err)
		id, _ := filepath.Rel(*outDir, filepath.Dir(p))
		c := cand{id: id, text: string(b)}
		grp := filepath.Dir(id)
		var flags, ops []string
		exit, errBlob := "", ""
		for _, l := range strings.Split(string(b), "\n") {
			k, v, _ := strings.Cut(l, " ")
			h, _, _ := strings.Cut(v, " ")
			switch k {
			case "soffice":
				return nil
			case "arg":
				if strings.HasPrefix(v, "-") {
					n, _, _ := strings.Cut(v, "=")
					flags = append(flags, n)
				}
			case "in", "stdin", "stdout", "stderr":
				if h != "" && !slices.Contains(c.blobs, h) {
					c.blobs = append(c.blobs, h)
				}
				if k == "stderr" {
					errBlob = h
				}
			case "exit":
				exit = v
			case "ops":
				ops = strings.Fields(v)
			}
		}
		for _, h := range c.blobs {
			if _, ok := size[h]; !ok {
				st, err := os.Stat(filepath.Join(*outDir, "blobs", h[:2], h))
				must(err)
				size[h] = int(st.Size())
			}
			c.size += size[h]
		}
		if c.size > 60_000 {
			return nil
		}
		for _, f := range flags {
			c.feats = append(c.feats, grp+" "+f+" "+exit)
		}
		c.feats = append(c.feats, grp+" "+exit)
		if len(ops) == 1 {
			c.feats = append(c.feats, "op "+grp+" "+ops[0]+" "+exit)
			if exit == "0" {
				c.feats = append(c.feats, "op2 "+grp+" "+ops[0])
			}
		}
		if exit != "0" {
			e, err := os.ReadFile(filepath.Join(*outDir, "blobs", errBlob[:2], errBlob))
			must(err)
			for _, m := range regexp.MustCompile(`"code": ?"([a-z_]+)"`).FindAllSubmatch(e, -1) {
				c.feats = append(c.feats, "code "+grp+" "+string(m[1]))
			}
		}
		if *only != "" {
			c.feats = nil
			if slices.Contains(named, id) {
				c.feats = []string{"case " + id}
			}
		}
		cs = append(cs, c)
		return nil
	}))
	need := map[string]int{}
	for _, c := range cs {
		for _, f := range c.feats {
			if strings.HasPrefix(f, "op2 ") {
				need[f] = 2
			} else {
				need[f] = 1
			}
		}
	}
	taken, chosen, total := map[string]bool{}, map[int]bool{}, 0
	// What the set already holds stays as it is and counts.
	must(filepath.WalkDir(*subset, func(p string, d fs.DirEntry, err error) error {
		must(err)
		if d.IsDir() {
			return nil
		}
		st, err := d.Info()
		must(err)
		total += int(st.Size())
		if d.Name() != "case" {
			taken[d.Name()] = true
			return nil
		}
		id, err := filepath.Rel(*subset, filepath.Dir(p))
		must(err)
		if i := slices.IndexFunc(cs, func(c cand) bool { return c.id == id }); i >= 0 {
			chosen[i] = true
			for _, f := range cs[i].feats {
				need[f]--
			}
		}
		return nil
	}))
	for {
		// The case that covers the most still missing per added byte.
		best, score := -1, 0.0
		for i, c := range cs {
			if chosen[i] {
				continue
			}
			gain := 0
			for _, f := range c.feats {
				if need[f] > 0 {
					gain++
				}
			}
			if gain == 0 {
				continue
			}
			cost := 400 + len(c.text)
			for _, h := range c.blobs {
				if !taken[h] {
					cost += size[h]
				}
			}
			if s := float64(gain) / float64(cost); s > score && total+cost <= *budget {
				best, score = i, s
			}
		}
		if best < 0 {
			break
		}
		c := cs[best]
		chosen[best] = true
		for _, f := range c.feats {
			need[f]--
		}
		total += len(c.text)
		for _, h := range c.blobs {
			if !taken[h] {
				taken[h] = true
				total += size[h]
				b, err := os.ReadFile(filepath.Join(*outDir, "blobs", h[:2], h))
				must(err)
				must(os.MkdirAll(filepath.Join(*subset, "blobs", h[:2]), 0o755))
				must(os.WriteFile(filepath.Join(*subset, "blobs", h[:2], h), b, 0o644))
			}
		}
		must(os.MkdirAll(filepath.Join(*subset, c.id), 0o755))
		must(os.WriteFile(filepath.Join(*subset, c.id, "case"), []byte(c.text), 0o644))
	}
	missing := []string{}
	for _, f := range slices.Sorted(maps.Keys(need)) {
		if need[f] > 0 && !strings.HasPrefix(f, "op2 ") {
			missing = append(missing, f)
		}
	}
	fmt.Printf("%d cases known here, %d blobs, %d bytes; not covered: %q\n", len(chosen), len(taken), total, missing)
}

// tail is the start of an error text, for the log.
func tail(b []byte) string { return string(b[:min(len(b), 300)]) }

// seed gives a writing command its deterministic clock.
func seed(c *Case) {
	i := 0
	if slices.Contains(formats, c.Args[0]) {
		i = 1
	}
	if len(c.Args) <= i {
		return
	}
	f := ""
	if i == 1 {
		f = c.Args[0]
	}
	if c.Args[i] != "apply" && !(c.Args[i] == "create" && f == "vsdx") {
		return
	}
	for _, a := range c.Args {
		if strings.HasPrefix(a, "--clock") || strings.HasPrefix(a, "--seed") {
			return
		}
	}
	at := i + 1
	if i == 0 {
		at = min(2, len(c.Args))
	}
	extra := []string{"--clock", clock}
	if h := sha256.Sum256([]byte(c.key())); h[0]%8 == 0 && (f == "pptx" || f == "vsdx" || f == "xlsx") {
		extra = append(extra, "--seed", "42")
	}
	c.Args = slices.Insert(slices.Clone(c.Args), at, extra...)
}

var (
	docxID   = regexp.MustCompile(`(?:[^a-z-]id|data-ref)=\\"([^"\\]+)\\"`)
	docxAt   = regexp.MustCompile(`"(?:id|at|part|address)": ?"([^"\\]+)"`)
	pptxS    = regexp.MustCompile(`"slide": ?"(slide\d+)"`)
	objID    = regexp.MustCompile(`"id": ?"((?:slide|page|master)\d+/s\d+(?:[:/][a-z]*:?\d+)?)"`)
	vsdxP    = regexp.MustCompile(`"((?:page|master)\d+)"`)
	mediaRe  = regexp.MustCompile(`"(/(?:visio|ppt|word)/media/[^"\\]+)"`)
	xlsxS    = regexp.MustCompile(`"(sheet:[^"\\]+)"`)
	xlsxT    = regexp.MustCompile(`"((?:table|name):[^"\\]+)"`)
	words    = regexp.MustCompile(`([\p{L}\d]{2,12})`)
	textish  = regexp.MustCompile(`>([^<>"\\{]{2,40})<`)
	jsonText = regexp.MustCompile(`"(?:text|value|name|title)": ?"([^"\\]{2,40})"`)
)

// synth makes up cases from the recorded documents and the op tables.
func synth(docs map[string]map[string][]string, carrier map[string][]string) {
	rng := &sequence{1}
	in := func(f, h string) map[string]string { return map[string]string{"in." + f: h} }
	// Every fixture document, sampled per package that made it.
	sample := map[string][]string{}
	for _, f := range append(slices.Clone(formats), "unknown") {
		seen := map[string]bool{}
		tests := slices.Sorted(maps.Keys(docs[f]))
		for _, t := range tests {
			n := 250
			if strings.HasSuffix(t, "/read") || strings.HasSuffix(t, "/view") || strings.HasSuffix(t, "/cli") || strings.HasSuffix(t, "/model") || strings.HasSuffix(t, "/integrity") || t == "opc" {
				n = 700
			}
			for _, h := range hashOrder(docs[f][t], "s")[:min(n, len(docs[f][t]))] {
				if !seen[h] {
					seen[h] = true
					sample[f] = append(sample[f], h)
				}
			}
		}
		fmt.Println("documents", f, len(sample[f]))
	}
	if engine {
		// The engine's own tests hold documents of every format.
		for _, f := range formats {
			for _, h := range sample[f] {
				add("document", "", in(f, h), f, "read", "in."+f)
			}
		}
	}
	for _, h := range sample["unknown"] {
		f := formats[int(h[0])%4]
		add("document", "", in(f, h), f, "read", "in."+f)
		add("document", "", in(f, h), "read", "in."+f)
	}
	for _, f := range active {
		for i, h := range sample[f] {
			add("document", "", in(f, h), f, "read", "in."+f)
			if f == "docx" {
				add("document", "", in(f, h), f, "validate", "in."+f)
			}
			if i%25 == 0 {
				add("document", "", in(f, h), "read", "in."+f)
				add("document", "", in(f, h), f, "read", "in."+f, "--pretty")
				o := formats[rng.Intn(4)]
				add("document", "", in(f, h), o, "read", "in."+f)
			}
		}
		deep := hashOrder(sample[f], "deep")
		deep = deep[:min(110, len(deep))]
		// The biggest documents have the most in them.
		big := slices.Clone(sample[f])
		sort.Slice(big, func(i, j int) bool {
			a, b := len(load(big[i])), len(load(big[j]))
			if a != b {
				return a > b
			}
			return big[i] < big[j]
		})
		for _, h := range big[:min(30, len(big))] {
			if !slices.Contains(deep, h) {
				deep = append(deep, h)
			}
		}
		type probe struct{ read []byte }
		probes := make([]probe, len(deep))
		par(len(deep), func(i int) {
			probes[i].read = run(&Case{Args: []string{f, "read", "in." + f}, Files: in(f, deep[i])}).stdout
		})
		more := make([][]byte, len(deep))
		par(len(deep), func(i int) {
			r := probes[i].read
			switch f {
			case "pptx":
				for _, s := range uniq(pptxS, r, 4) {
					more[i] = append(more[i], run(&Case{Args: []string{f, "read", "in." + f, "--slide", s}, Files: in(f, deep[i])}).stdout...)
				}
			case "vsdx":
				for _, s := range uniq(vsdxP, r, 5) {
					fl := "--page"
					if s[0] == 'm' {
						fl = "--master"
					}
					more[i] = append(more[i], run(&Case{Args: []string{f, "read", "in." + f, fl, s}, Files: in(f, deep[i])}).stdout...)
				}
			case "xlsx":
				for _, s := range uniq(xlsxS, r, 3) {
					more[i] = append(more[i], run(&Case{Args: []string{f, "read", "in." + f, "--sheet", s, "--limit", "200"}, Files: in(f, deep[i])}).stdout...)
				}
			}
		})
		for i, h := range deep {
			r, m := probes[i].read, more[i]
			do := func(args ...string) {
				if rng.Intn(12) == 0 && args[1] != "xml" && !slices.Contains(args, "svg") {
					args = append(args, "--pretty")
				}
				add("flags", "", in(f, h), args...)
			}
			file := "in." + f
			pick := func(s []string) string {
				if len(s) == 0 {
					return "none"
				}
				return s[rng.Intn(len(s))]
			}
			queries := []string{"", "a", "e"}
			for _, w := range hashOrder(append(uniq(textish, r, 20), uniq(jsonText, m, 20)...), h) {
				if len(queries) < 6 {
					queries = append(queries, w)
				}
			}
			switch f {
			case "docx":
				for _, k := range []string{"document", "comments", "revisions", "bookmarks", "styles", "assets"} {
					do(f, "read", file, "--kind", k)
				}
				for _, v := range []string{"markup", "final", "original"} {
					do(f, "read", file, "--view", v)
					do(f, "find", file, pick(queries), "--view", v)
				}
				do(f, "read", file, "--kind", pick([]string{"comments", "revisions", "styles"}), "--view", "final")
				for _, q := range queries {
					do(f, "find", file, q)
				}
				do(f, "find", file, strings.ToUpper(pick(queries)), "--ignore-case")
				do(f, "xml", file)
				ids := append(uniq(docxID, r, 400), uniq(docxAt, r, 400)...)
				for _, id := range hashOrder(ids, h)[:min(6, len(ids))] {
					do(f, "xml", file, id)
				}
				do(f, "xml", file, pick([]string{"/word/document.xml", "/word/styles.xml", "[Content_Types].xml", "word/document.xml", "/word/nope.xml", "table:1", "section:1", "FFFFFFFF"}))
				o := deep[rng.Intn(len(deep))]
				two := map[string]string{"in.docx": h, "in2.docx": o}
				add("flags", "", two, f, "validate", file, "--against", "in2.docx")
				add("flags", "", two, f, "diff", file, "in2.docx")
				if i%6 == 0 {
					do(f, "diff", file, file)
				}
			case "pptx":
				for _, s := range uniq(pptxS, r, 3) {
					do(f, "read", file, "--slide", s)
					do(f, "read", file, "--slide", s, "--format", "svg")
					do(f, "read", file, "--slide", s, "--detail", "sites")
					do(f, "read", file, "--slide", s, "--detail", "full")
					do(f, "read", file, "--slide", s, "--units", "emu")
				}
				ids := hashOrder(uniq(objID, m, 200), h)
				for _, id := range ids[:min(3, len(ids))] {
					s, _, _ := strings.Cut(id, "/")
					do(f, "xml", file, id)
					do(f, "read", file, "--slide", s, "--ids", id, "--detail", "full")
				}
				if len(ids) > 1 {
					s, _, _ := strings.Cut(ids[0], "/")
					do(f, "read", file, "--slide", s, "--ids", ids[0]+","+ids[1], "--format", "svg")
					do(f, "read", file, "--slide", s, "--region", "0,0,200.5,150")
					do(f, "read", file, "--slide", s, "--region", "100,100,300,300", "--format", "svg", "--units", "emu")
				}
				for _, q := range queries {
					do(f, "find", file, q)
				}
				do(f, "find", file, strings.ToUpper(pick(queries)), "--ignore-case", "--limit", "2")
				do(f, "find", file, pick(queries), "--slide", pick(uniq(pptxS, r, 3)))
				if i%8 == 0 {
					do(f, "xml", file, "slide1/s99999")
					do(f, "xml", file, "nonsense")
					do(f, "read", file, "--slide", "slide99")
					do(f, "read", file, "--format", "svg")
					do(f, "read", file, "--slide", "slide1", "--region", "1,2,x")
				}
				if i%3 == 0 {
					s := pick(uniq(pptxS, r, 3))
					add("flags", "", in(f, h), f, "render", file, "--slide", s, "-o", "out.png", "--scale", "0.5")
					add("flags", "", in(f, h), f, "render", file, "--slide", s, "-o", "out.png", "--overlay", "ids,sites,glue")
				}
			case "vsdx":
				for _, s := range uniq(vsdxP, r, 4) {
					fl := "--page"
					if s[0] == 'm' {
						fl = "--master"
					}
					do(f, "read", file, fl, s)
					do(f, "read", file, fl, s, "--format", "svg")
					do(f, "read", file, fl, s, "--detail", pick([]string{"sites", "full"}))
					do(f, "read", file, fl, s, "--detail", "full", "--units", "in")
				}
				ids := hashOrder(uniq(objID, m, 200), h)
				for _, id := range ids[:min(3, len(ids))] {
					s, _, _ := strings.Cut(id, "/")
					do(f, "xml", file, id)
					if s[0] == 'p' {
						do(f, "read", file, "--page", s, "--ids", id, "--detail", "full")
						do(f, "read", file, "--page", s, "--region", "50,50,200,300")
						do(f, "read", file, "--page", s, "--ids", id, "--format", "svg")
					}
					if rng.Intn(3) == 0 {
						do(f, "media", file, id)
					}
				}
				for _, p := range uniq(mediaRe, append(slices.Clone(r), m...), 3) {
					do(f, "media", file, p)
				}
				do(f, "find", file, pick(queries), "--page", pick(uniq(vsdxP, r, 3)))
				for _, q := range queries {
					do(f, "find", file, q)
				}
				do(f, "find", file, strings.ToUpper(pick(queries)), "--ignore-case", "--limit", "2")
				if i%3 == 0 {
					s := pick(uniq(vsdxP, r, 1))
					add("flags", "", in(f, h), f, "render", file, "--page", s, "-o", "out.png", "--renderer", "svg", "--scale", "0.5")
					add("flags", "", in(f, h), f, "render", file, "--page", s, "-o", "out.png", "--renderer", "svg", "--overlay", "ids,sites,glue")
				}
			case "xlsx":
				for _, k := range []string{"workbook", "comments", "names", "tables", "styles"} {
					do(f, "read", file, "--kind", k)
				}
				for _, s := range uniq(xlsxS, r, 3) {
					name := strings.TrimPrefix(s, "sheet:")
					for _, v := range []string{"cells", "values", "formulas"} {
						do(f, "read", file, "--sheet", s, "--view", v)
					}
					do(f, "read", file, "--sheet", s, "--view", "formulas", "--group")
					do(f, "read", file, "--sheet", s, "--detail", "styles")
					do(f, "read", file, "--sheet", s, "--limit", pick([]string{"1", "3", "0", "10"}))
					do(f, "read", file, "--sheet", s, "--kind", "comments")
					q := name
					if strings.ContainsAny(name, " '-") || name == "" {
						q = "'" + strings.ReplaceAll(name, "'", "''") + "'"
					}
					do(f, "read", file, "--range", q+"!"+pick([]string{"A1:D10", "B2", "1:3", "A:C", "C3:A1", "$A$1:B2"}))
					do(f, "read", file, "--range", q+"!B1:C5", "--detail", "styles", "--view", "values")
					do(f, "find", file, pick(queries), "--sheet", s)
				}
				for _, t := range uniq(xlsxT, r, 3) {
					do(f, "read", file, "--range", t)
				}
				for _, q := range queries {
					do(f, "find", file, q)
				}
				do(f, "find", file, pick([]string{"SUM", "A1", "+", "="}), "--view", "formulas")
				do(f, "find", file, strings.ToUpper(pick(queries)), "--ignore-case", "--limit", "2")
			}
		}
		mutate(f, deep, rng)
	}
	// Before and after of recorded edits, through diff and validate.
	n := 0
	var edits []*Case
	for _, c := range cases {
		if len(c.Args) > 1 && c.Args[0] == "docx" && c.Args[1] == "apply" && c.src == "recorded" {
			edits = append(edits, c)
		}
	}
	rng.Shuffle(len(edits), func(i, j int) { edits[i], edits[j] = edits[j], edits[i] })
	edits = edits[:min(700, len(edits))]
	outs := make([][]byte, len(edits))
	par(len(edits), func(i int) {
		for _, b := range run(edits[i]).outs {
			outs[i] = b
		}
	})
	for i, c := range edits {
		if len(outs[i]) > 0 && n < 350 && c.Files["in.docx"] != "" {
			n++
			fs := map[string]string{"in.docx": c.Files["in.docx"], "in2.docx": blob(outs[i])}
			a := []string{"docx", "diff", "in.docx", "in2.docx"}
			if n%4 == 0 {
				a = append(a, "--changed", "ids")
			}
			add("diff", "", fs, a...)
			if n%3 == 0 {
				add("diff", "", fs, "docx", "validate", "in2.docx", "--against", "in.docx")
			}
		}
	}
	variants(rng)
	rules(carrier)
	evalPlans(carrier)
	help()
	badLines(carrier)
	sofficeCases(rng)
}

// variants reruns a sample of applies in the other output modes.
func variants(rng *sequence) {
	by := map[string][]*Case{}
	for _, c := range cases {
		if c.src == "recorded" && len(c.Args) > 1 && c.Args[1] == "apply" && c.Files["plan.json"] != "" && c.Files["in."+c.Args[0]] != "" {
			by[c.Args[0]] = append(by[c.Args[0]], c)
		}
	}
	for _, f := range active {
		s := by[f]
		rng.Shuffle(len(s), func(i, j int) { s[i], s[j] = s[j], s[i] })
		for i, c := range s[:min(240, len(s))] {
			base := []string{f, "apply", "in." + f, "plan.json", "--clock", clock}
			switch i % 6 {
			case 0:
				add("variant", "", c.Files, append(base, "--dry-run", "--changed", "ids")...)
			case 1:
				add("variant", "", c.Files, append(base, "--changed", "ids")...)
			case 2:
				add("variant", "", c.Files, append(base, "--pretty", "-o", "out."+f)...)
			case 3:
				fs := map[string]string{}
				for k, v := range c.Files {
					if k != "plan.json" {
						fs[k] = v
					}
				}
				add("variant", c.Files["plan.json"], fs, f, "apply", "in."+f, "-", "--clock", clock, "--out=out."+f)
			case 4:
				add("variant", "", c.Files, "apply", "in."+f, "plan.json", "--clock", clock, "-o", "nodir/out."+f)
			case 5:
				add("variant", "", c.Files, "apply", "in."+f, "plan.json", "--clock="+clock, "--dry-run")
			}
		}
	}
}

// rules applies the example of every operation rule, and every operation malformed.
func rules(carrier map[string][]string) {
	one := func(f, ex string) {
		if ex == "" || !slices.Contains(active, f) || len(carrier[f]) == 0 {
			return
		}
		plan := `{"ops":[` + ex + `]}`
		for _, h := range carrier[f][:min(1, len(carrier[f]))] {
			add("rule", "", map[string]string{"in." + f: h, "plan.json": blob([]byte(plan))}, f, "apply", "--clock", clock, "in."+f, "plan.json")
		}
		if f == "docx" {
			p := `{"author":"A","change_mode":"track","ops":[` + ex + `]}`
			add("rule", "", map[string]string{"in." + f: carrier[f][0], "plan.json": blob([]byte(p))}, f, "apply", "--clock", clock, "in."+f, "plan.json")
			p = strings.Replace(p, "track", "direct", 1)
			add("rule", "", map[string]string{"in." + f: carrier[f][0], "plan.json": blob([]byte(p))}, f, "apply", "--clock", clock, "in."+f, "plan.json")
		}
	}
	for _, d := range docxops.Ops {
		for _, r := range d.Rules {
			one("docx", r.Example)
		}
	}
	for _, d := range xlsxops.Ops {
		for _, r := range d.Rules {
			one("xlsx", r.Example)
		}
	}
	names := opNames()
	for _, f := range active {
		for _, n := range names[f] {
			one(f, `{"op":"`+n+`"}`)
			one(f, `{"op":"`+n+`","at":"nope","bogus":1}`)
			one(f, `{"op":"`+n+`","at":null}`)
			one(f, `{"op":"`+n+`","at":5}`)
		}
	}
}

// opNames returns the operations of each format, in table order.
func opNames() map[string][]string {
	m := map[string][]string{}
	for _, d := range docxops.Ops {
		m["docx"] = append(m["docx"], d.Name)
	}
	for _, d := range pptxops.Ops {
		m["pptx"] = append(m["pptx"], d.Name)
	}
	for _, d := range vsdxops.Ops {
		m["vsdx"] = append(m["vsdx"], d.Name)
	}
	for _, d := range xlsxops.Ops {
		m["xlsx"] = append(m["xlsx"], d.Name)
	}
	return m
}

// evalPlans applies the plans of the evaluation.
func evalPlans(carrier map[string][]string) {
	ps, _ := filepath.Glob(filepath.Join(*evalDir, "*.json"))
	for _, p := range ps {
		b, err := os.ReadFile(p)
		must(err)
		for _, h := range carrier["pptx"][:min(2, len(carrier["pptx"]))] {
			add("eval", "", map[string]string{"in.pptx": h, "plan.json": blob(b)}, "pptx", "apply", "in.pptx", "plan.json", "--clock", clock)
		}
	}
}

// help asks for every help topic, right and wrong.
func help() {
	for _, a := range [][]string{{}, {"help"}, {"--help"}, {"-h"}, {"--version"}, {"help", "ops"}, {"help", "read"}, {"help", "zzz"}, {"help", "docx", "read"}, {"help", "pptx", "ops", "x"}, {"frob"}, {"read"}, {"create", "x"}, {"-x"}} {
		add("help", "", nil, a...)
	}
	names := opNames()
	for _, f := range active {
		topics := []string{"ops", "html", "hazards", "values", "help", "read", "find", "apply", "create", "xml", "diff", "validate", "render", "media", "debug", "zzz", "", "OPS", "object", "formulas", "units", "fonts"}
		for _, t := range append(topics, names[f]...) {
			add("help", "", nil, f, "help", t)
		}
		for _, n := range names[f] {
			add("help", "", nil, "help", n)
			add("help", "", nil, "help", f, n)
			add("help", "", nil, f, "help", n[:len(n)-1])
		}
		for _, c := range []string{"read", "find", "apply", "create", "xml", "diff", "validate", "render", "media", "nope", "help", "--version", "--help", "-h"} {
			add("help", "", nil, f, c)
			add("help", "", nil, f, c, "--help")
			add("help", "", nil, f, c, "-h", "--bogus")
		}
		add("help", "", nil, f)
		add("help", "", nil, f, "help")
		add("help", "", nil, f, "help", "a", "b")
	}
}

// badLines makes up command lines and plans that are wrong.
func badLines(carrier map[string][]string) {
	flags := []string{"slide", "page", "master", "format", "detail", "ids", "region", "units", "kind", "view", "group", "limit", "sheet", "range", "ignore-case", "dry-run", "changed", "clock", "seed", "recalc", "out", "pretty", "against", "overlay", "scale", "renderer"}
	planOf := map[string]string{"docx": `{"author":"A","change_mode":"track","ops":[{"op":"text.replace","at":"00000001","select":"a","with":"b"}]}`,
		"pptx": `{"ops":[{"op":"object.delete","at":"slide1/s2"}]}`, "xlsx": `{"ops":[{"op":"cell.set","at":"Sheet1!A1","value":1}]}`, "vsdx": `{"ops":[{"op":"object.delete","at":"page0/s1"}]}`}
	for _, f := range active {
		if len(carrier[f]) == 0 {
			continue
		}
		h := carrier[f][0]
		file := "in." + f
		for _, c := range []string{"read", "find", "apply", "create", "xml", "diff", "validate", "render", "media"} {
			pos := map[string][]string{"read": {file}, "find": {file, "a"}, "apply": {file, "plan.json"}, "create": {"plan.json"}, "xml": {file, "slide1/s2"}, "diff": {file, file}, "validate": {file}, "render": {file}, "media": {file, "page0/s1"}}[c]
			try := func(args ...string) {
				cc := &Case{Args: append([]string{f, c}, args...), Files: map[string]string{file: h, "plan.json": blob([]byte(planOf[f]))}, src: "command line"}
				seed(cc)
				addCase(cc)
			}
			try(pos[:len(pos)-1]...)
			try(append(slices.Clone(pos), "extra", "more")...)
			try(append(slices.Clone(pos), "--bogus")...)
			try(append(slices.Clone(pos), "-z")...)
			try(append(slices.Clone(pos), "--pretty", "--pretty")...)
			try(append(slices.Clone(pos), "--pretty=yes")...)
			try(append([]string{"--"}, pos...)...)
			try(append(slices.Clone(pos), "-o")...)
			try(append(slices.Clone(pos), "-o", "a", "--out", "b")...)
			try(append([]string{"missing." + f}, pos[1:]...)...)
			try(append([]string{""}, pos[1:]...)...)
			try(append([]string{"-"}, pos[1:]...)...)
			if len(pos) > 1 {
				try(pos[0], "missing.json")
				try(pos[0], "")
				try(pos[0], "-")
			}
			for _, fl := range flags {
				try(append(slices.Clone(pos), "--"+fl)...)
				values := []string{"", "zzz", "1", "-1", "99999999999999999999", "1.5", "slide1", "page0", "2020-13-01T00:00:00Z"}
				for _, v := range hashOrder(values, f+c+fl)[:3] {
					try(append(slices.Clone(pos), "--"+fl+"="+v)...)
				}
			}
		}
		for _, p := range []string{"", " ", "{", "[]", "null", "{}", `{"ops":[]}`, `{"ops":{}}`, `{"ops":[1]}`, `{"ops":[{}]}`, `{"ops":[{"op":1}]}`, `{"ops":[{"op":"zzz"}]}`,
			`{"ops":[{"op":"a","op":"b"}]}`, `{"ops":[],"ops":[]}`, `{"contract":99,"ops":[{"op":"x"}]}`, `{"contract":"1","ops":[{"op":"x"}]}`, `{"base":"x","ops":[{"op":"x"}]}`,
			`{"base":"sha256:` + strings.Repeat("0", 64) + `","ops":[{"op":"object.delete","at":"x"}]}`, "\ufeff{}", "{\"ops\":\n [\n  {\"op\": \"é\", \"x\": tru}]}", `{"ops":[{"op":"\ud800"}]}`, `{"ops":[{"op":"\u00e9\n"}]}`,
			`{"extra":1,"ops":[{"op":"x"}]}`, `{"ops":[{"op":"x"}]} trailing`, `{"ops":[{"op":"x",}]}`, "{\"ops\":[{\"op\":\"\x01\"}]}", "{\"ops\":[{\"op\":\"\xff\"}]}", strings.Repeat("[", 5000), `{"ops":[{"op":01}]}`, `{"ops":[{"op":1e999}]}`,
			`{"units":"pt","ops":[{"op":"object.move","at":"page0/s1","dx":1}]}`, `{"author":"","change_mode":"track","ops":[{"op":"text.replace"}]}`, `{"author":"A","change_mode":"x","ops":[{"op":"text.replace"}]}`} {
			add("command line", "", map[string]string{file: h, "plan.json": blob([]byte(p))}, f, "apply", "--clock", clock, file, "plan.json")
			if f == "vsdx" || f == "xlsx" {
				a := []string{f, "create", "plan.json", "-o", "out." + f}
				if f == "vsdx" {
					a = append(a, "--clock", clock)
				}
				add("command line", "", map[string]string{"plan.json": blob([]byte(p))}, a...)
			}
			if f == "docx" {
				add("command line", blob([]byte(p)), nil, f, "create", "-", "-o", "out.docx")
			}
		}
		add("command line", "", map[string]string{"adir": "dir"}, f, "read", "adir")
		add("command line", "", map[string]string{"adir": "dir"}, "read", "adir")
		for _, junk := range []string{"", "PK", "not a zip", "PK\x05\x06" + strings.Repeat("\x00", 18), "\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1" + strings.Repeat("\x00", 600)} {
			for _, c := range [][]string{{f, "read", file}, {"read", file}, {f, "find", file, "a"}, {f, "xml", file, "slide1/s1"}, {f, "validate", file}, {f, "diff", file, file}, {f, "apply", file, "plan.json"}} {
				add("command line", "", map[string]string{file: blob([]byte(junk)), "plan.json": blob([]byte(planOf[f]))}, c...)
			}
		}
	}
	if slices.Contains(active, "vsdx") {
		add("command line", "", nil, "vsdx", "create", "-o", "out.vsdx", "--clock", clock)
		add("command line", "", nil, "vsdx", "create", "-o", "out.vsdx", "--clock", clock, "--dry-run", "--pretty")
	}
	if !slices.Contains(active, "xlsx") {
		return
	}
	add("command line", "", nil, "xlsx", "create", "-o", "out.xlsx")
	add("command line", "", nil, "xlsx", "create", "-o", "nodir/out.xlsx")
	add("command line", "", nil, "xlsx", "create", "-o", "out.xlsx", "--dry-run")
}

// sofficeCases are a few runs of the real LibreOffice.
func sofficeCases(rng *sequence) {
	n := map[string]int{}
	for _, c := range slices.Clone(cases) {
		if len(c.Args) < 3 || c.src != "flags" && c.src != "recorded" {
			continue
		}
		k := c.Args[0] + c.Args[1]
		if k == "pptxrender" || k == "vsdxrender" || k == "xlsxapply" && slices.Contains(c.Args, "--recalc") {
			if n[k]++; n[k] > 12 {
				continue
			}
			d := &Case{Args: slices.Clone(c.Args), Files: c.Files, Soffice: true, src: "soffice"}
			for i, a := range d.Args {
				if a == "--renderer" && i+1 < len(d.Args) {
					d.Args[i+1] = "libreoffice"
				}
			}
			addCase(d)
		}
	}
}

// mutate reads damaged variants of documents: cut, bytes changed, and
// members edited, dropped or doubled.
func mutate(f string, deep []string, rng *sequence) {
	n := 0
	for _, h := range deep {
		if n >= 45 {
			break
		}
		src := load(h)
		if len(src) > 120_000 {
			continue
		}
		n++
		emit := func(b []byte) {
			in := map[string]string{"in." + f: blob(b)}
			add("damaged", "", in, f, "read", "in."+f)
			switch rng.Intn(6) {
			case 0:
				add("damaged", "", in, "read", "in."+f)
			case 1:
				if f == "docx" {
					add("damaged", "", in, f, "validate", "in."+f)
				} else if f != "pptx" {
					add("damaged", "", in, f, "find", "in."+f, "a")
				}
			case 2:
				if f == "pptx" {
					add("damaged", "", in, f, "read", "in."+f, "--slide", "slide1")
				} else if f == "vsdx" {
					add("damaged", "", in, f, "read", "in."+f, "--page", "page0", "--detail", "full")
				} else if f == "xlsx" {
					add("damaged", "", in, f, "read", "in."+f, "--sheet", "sheet:Sheet1")
				}
			}
		}
		emit(src[:rng.Intn(len(src))])
		emit(src[:len(src)-1-rng.Intn(min(60, len(src)-1))])
		for range 3 {
			b := slices.Clone(src)
			for range 1 + rng.Intn(3) {
				b[rng.Intn(len(b))] = byte(rng.Intn(256))
			}
			emit(b)
		}
		zr, err := zip.NewReader(bytes.NewReader(src), int64(len(src)))
		if err != nil || len(zr.File) == 0 {
			continue
		}
		type mem struct {
			name string
			data []byte
		}
		var ms []mem
		for _, zf := range zr.File {
			r, err := zf.Open()
			if err != nil {
				continue
			}
			b, err := io.ReadAll(r)
			if err != nil {
				continue
			}
			ms = append(ms, mem{zf.Name, b})
		}
		if len(ms) == 0 {
			continue
		}
		build := func(ms []mem) []byte {
			var b bytes.Buffer
			w := zip.NewWriter(&b)
			for _, m := range ms {
				z, err := w.Create(m.name)
				if err != nil {
					return nil
				}
				if _, err := z.Write(m.data); err != nil {
					return nil
				}
			}
			if w.Close() != nil {
				return nil
			}
			return b.Bytes()
		}
		for range 9 {
			c := slices.Clone(ms)
			k := rng.Intn(len(c))
			d := slices.Clone(c[k].data)
			switch op := rng.Intn(8); {
			case op == 0:
				c = slices.Delete(c, k, k+1)
			case op == 1:
				c = append(c, c[k])
			case len(d) < 10:
				c[k].data = nil
			case op == 2:
				i := rng.Intn(len(d))
				c[k].data = d[:i]
			case op == 3:
				i := rng.Intn(len(d) - 1)
				c[k].data = slices.Delete(d, i, min(len(d), i+1+rng.Intn(40)))
			case op == 4: // an attribute's value
				vals := regexp.MustCompile(`="([^"]*)"`).FindAllSubmatchIndex(d, -1)
				if len(vals) > 0 {
					v := vals[rng.Intn(len(vals))]
					with := []string{"", "-1", "99999999999999", "abc", "0", "&lt;", "1.5", "NaN", "é", "true", " 5 "}[rng.Intn(11)]
					c[k].data = slices.Concat(d[:v[2]], []byte(with), d[v[3]:])
				}
			case op == 5: // an element doubled or a tag renamed
				tags := regexp.MustCompile(`<[A-Za-z][^<>]*/>`).FindAllIndex(d, -1)
				if len(tags) > 0 {
					v := tags[rng.Intn(len(tags))]
					c[k].data = slices.Concat(d[:v[1]], d[v[0]:v[1]], d[v[1]:])
				}
			case op == 6:
				tags := regexp.MustCompile(`<[A-Za-z][^<>]*/>`).FindAllIndex(d, -1)
				if len(tags) > 0 {
					v := tags[rng.Intn(len(tags))]
					c[k].data = slices.Concat(d[:v[0]], d[v[1]:])
				}
			default:
				i := rng.Intn(len(d))
				junk := []string{"<x>", "&bogus;", "&#0;", "<!--", "]]>", "\x00", "\xff\xfe", "<!DOCTYPE a [<!ENTITY b \"c\">]>", "\""}[rng.Intn(9)]
				c[k].data = slices.Concat(d[:i], []byte(junk), d[i:])
			}
			if b := build(c); b != nil {
				emit(b)
			}
		}
	}
}
