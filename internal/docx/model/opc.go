package model

import "github.com/jhnoel/documentdriver/internal/opc"

// OPC returns the opc package under the read model, for the shared
// engine's readers (the core properties).
func (p *Package) OPC() *opc.Package { return p.opc }
