package read

import (
	"bytes"
	"encoding/json"
	"io"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// WritePage reads one page (or master, for an address master<N>) of
// input and streams its JSON result to w in the layout Page uses:
// base, page, name, units, size, orientation, background,
// background_page, layers, objects, connections, hazards, notes, and
// a trailing newline. The head, each object and the tail are each
// marshalled once, through one reused cli.ObjectEncoder, so no
// output buffer is held and no object is marshalled twice (chunk
// RM3). An error before output starts keeps its code (not_found,
// unreadable_target); a marshal or write failure after the page is
// built is reported as io, as cli.WriteJSON reports it, because
// every value is a plain Go value and no marshal can fail for one.
func WritePage(w io.Writer, input []byte, base, address string, o Options) error {
	a, err := containerAddr(address)
	if err != nil {
		return err
	}
	r, err := OpenPages(input)
	if err != nil {
		return err
	}
	defer r.Close()
	return r.write(w, a, base, address, o)
}

// containerAddr parses address, which must name a page or a master.
func containerAddr(address string) (vsd.Address, error) {
	a, err := vsd.Parse(address)
	if err != nil {
		return a, cli.Errorf(cli.CodeNotFound, "", "%s", err)
	}
	if a.Kind != vsd.KindPage && a.Kind != vsd.KindMaster {
		return a, cli.Errorf(cli.CodeNotFound, "", "no page %q in the drawing's page list", address)
	}
	return a, nil
}

// keepRead is how many bytes Pages reads before it opens the drawing again
// to let go of what it holds.
const keepRead = 64 << 20

// Pages reads pages of a drawing opened once. The masters and styles a
// page uses are kept for the pages after it, the pages are not. The drawing
// is opened again after each keep bytes read, so that many pages do not hold
// more than the read limits let one page hold, and keep.
type Pages struct {
	input []byte
	keep  int64
	read  int64 // bytes read since the drawing was opened
	pkg   *opc.Package
	d     *doc.Document
	r     *inherit.Resolver
	// recount gives each page the read limits of a drawing just opened.
	recount func() int64
}

// OpenPages opens the drawing input, as Page does. The caller closes it.
func OpenPages(input []byte) (*Pages, error) {
	r := &Pages{input: input, keep: keepRead}
	if err := r.open(); err != nil {
		return nil, err
	}
	return r, nil
}

// open opens the drawing, afresh when it was open.
func (r *Pages) open() error {
	pkg, d, res, err := openDoc(r.input)
	if err != nil {
		return err
	}
	r.pkg, r.d, r.r, r.recount, r.read = pkg, d, res, pkg.MarkReads(), 0
	return nil
}

// Close closes the drawing.
func (r *Pages) Close() error { return r.pkg.Close() }

// Page reads one page (or master) as Page does. A note on a master or a
// style is in every result from the first page that uses it on.
func (r *Pages) Page(base, address string, o Options) ([]byte, error) {
	a, err := containerAddr(address)
	if err != nil {
		return nil, err
	}
	var buf bytes.Buffer
	if err := r.write(&buf, a, base, address, o); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}

// write streams the page or master a, parsed from address, to w.
func (r *Pages) write(w io.Writer, a vsd.Address, base, address string, o Options) error {
	r.read += r.recount()
	if r.read > r.keep {
		if err := r.Close(); err != nil {
			return err
		}
		if err := r.open(); err != nil {
			return err
		}
	}
	d := r.d
	in := o.Units == "in"
	units := "pt"
	if in {
		units = "in"
	}
	full := o.Detail == "full"
	// ReleaseNodes: BuildPage drops every Object.Node once the glue
	// pass is done, so the page tree is not held while the page is
	// marshalled. read.XML, edit and the model tests keep the nodes.
	mo := model.Options{Sites: o.Detail == "sites" || full, Full: full, ReleaseNodes: true, Checkpoint: o.Checkpoint}
	var p *model.Page
	var err error
	if a.Kind == vsd.KindMaster {
		m, ok := d.Master(a.Container)
		if !ok {
			return cli.Errorf(cli.CodeNotFound, "--master", "no master %s: not found", address).WithHint(exist(d, a.Kind))
		}
		p, err = model.BuildMaster(d, r.r, m, mo)
		if err != nil {
			return &cli.Error{Code: cli.CodeUnreadableTarget, Path: "--master", Message: "the master cannot be read", Detail: err.Error(), Cause: err}
		}
	} else {
		e, ok := pageEntry(d, a.Container, a.PageDup)
		if !ok {
			return cli.Errorf(cli.CodeNotFound, "--page", "no page %q in the drawing's page list", address).WithHint(exist(d, a.Kind))
		}
		p, err = model.BuildPage(d, r.r, e, mo)
		if err != nil {
			return &cli.Error{Code: cli.CodeUnreadableTarget, Path: "--page", Message: "the page cannot be read", Detail: err.Error(), Cause: err}
		}
	}
	head := pageHeadJSON{Base: base, Page: p.ID, Name: p.Name, Units: units,
		Orientation: p.Orientation, PrintOrientation: p.PrintOrientation,
		Background: p.Background, BackgroundPage: p.BackPage,
		Layers: []layerJSON{}}
	if p.HasSize {
		head.Size = []json.Number{json.Number(vsd.ShowInches(p.W, in)), json.Number(vsd.ShowInches(p.H, in))}
	}
	for _, l := range p.Layers {
		lj := layerJSON{ID: l.ID, Name: l.Name, Index: l.Index, Visible: l.Visible, Print: l.Print, Lock: l.Lock}
		if l.Color != "" {
			lj.Color = &layerColorJSON{Hex: l.Color}
			if l.HasTransparency && l.Transparency != 0 {
				lj.Color.Transparency = json.Number(geom.FormatNum(l.Transparency))
			}
		}
		head.Layers = append(head.Layers, lj)
	}
	tail := pageTailJSON{Connections: []connectionJSON{}, Hazards: []hazardJSON{}, Notes: []Note{}}
	for _, c := range p.Connections {
		tail.Connections = append(tail.Connections, connectionJSON{Connector: c.Connector, From: c.From, To: c.To, FromGlue: c.FromGlue, ToGlue: c.ToGlue})
	}
	for _, h := range p.Hazards {
		tail.Hazards = append(tail.Hazards, hazardJSON{Kind: h.Kind, ID: h.ID, Detail: h.Detail})
	}
	for _, n := range d.Notes {
		tail.Notes = append(tail.Notes, Note{At: n.At, Reason: n.Reason})
	}
	for _, n := range p.Notes {
		tail.Notes = append(tail.Notes, Note{At: n.At, Reason: n.Reason})
	}
	for _, n := range r.r.Notes() {
		tail.Notes = append(tail.Notes, Note{At: n.At, Reason: n.Reason})
	}
	return writePageJSON(w, head, tail, selectObjects(p, o), in, full)
}

// writePageJSON streams a built page result to w: the marshalled head
// (without its closing brace), then the objects one by one, then the
// marshalled tail (without its opening brace), through one reused
// cli.ObjectEncoder, each value marshalled once. A marshal or write
// failure is io, as cli.WriteJSON reports one.
func writePageJSON(w io.Writer, head pageHeadJSON, tail pageTailJSON, objects []*model.Object, in, full bool) error {
	enc := cli.NewObjectEncoder(w)
	headB, err := enc.EncodeBuffered(head)
	if err != nil {
		return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
	}
	if _, err := w.Write(headB[:len(headB)-1]); err != nil {
		return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
	}
	if err := enc.WriteString(`,"objects":[`); err != nil {
		return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
	}
	for i, obj := range objects {
		if i > 0 {
			if err := enc.WriteString(","); err != nil {
				return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
			}
		}
		if err := enc.Encode(objectJSONOf(obj, in, full)); err != nil {
			return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
		}
	}
	if err := enc.WriteString("],"); err != nil {
		return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
	}
	tailB, err := enc.EncodeBuffered(tail)
	if err != nil {
		return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
	}
	if _, err := w.Write(tailB[1:]); err != nil {
		return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
	}
	if err := enc.WriteString("\n"); err != nil {
		return cli.Errorf(cli.CodeIO, "", "write the result: %v", err)
	}
	return nil
}
