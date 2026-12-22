package main

import (
	"bytes"
	"debug/elf"
	"debug/macho"
	"encoding/binary"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// header returns the bytes of a program header.
func header(t *testing.T, h any) []byte {
	t.Helper()
	var b bytes.Buffer
	if err := binary.Write(&b, binary.LittleEndian, h); err != nil {
		t.Fatal(err)
	}
	return b.Bytes()
}

// elfProgram returns the header of a 64-bit ELF program for machine m.
func elfProgram(t *testing.T, m elf.Machine) []byte {
	t.Helper()
	h := elf.Header64{Type: uint16(elf.ET_EXEC), Machine: uint16(m), Version: uint32(elf.EV_CURRENT), Ehsize: 64, Shentsize: 64}
	copy(h.Ident[:], elf.ELFMAG)
	h.Ident[elf.EI_CLASS], h.Ident[elf.EI_DATA], h.Ident[elf.EI_VERSION] = byte(elf.ELFCLASS64), byte(elf.ELFDATA2LSB), byte(elf.EV_CURRENT)
	return header(t, h)
}

// machoProgram returns the header of a 64-bit Mach-O program for cpu.
func machoProgram(t *testing.T, cpu macho.Cpu) []byte {
	t.Helper()
	h := macho.FileHeader{Magic: macho.Magic64, Cpu: cpu, Type: macho.TypeExec}
	return append(header(t, h), 0, 0, 0, 0)
}

// TestReadProgram checks that the program of the directory is taken as it
// is under its platform's name, and that one that is not there, or is for
// another platform, is an error.
func TestReadProgram(t *testing.T) {
	programs := map[string][]byte{
		"linux/amd64":  elfProgram(t, elf.EM_X86_64),
		"linux/arm64":  elfProgram(t, elf.EM_AARCH64),
		"darwin/arm64": machoProgram(t, macho.CpuArm64),
		"wasip1/wasm":  []byte("\x00asm\x01\x00\x00\x00"),
		// None of these is a platform of a release.
		"linux/EM_RISCV":    elfProgram(t, elf.EM_RISCV),
		"darwin/amd64":      machoProgram(t, macho.CpuAmd64),
		"no ELF, Mach-O or": []byte("#!/bin/sh\n"),
		"ELF header":        []byte(elf.ELFMAG),
		"Mach-O header":     []byte("\xcf\xfa\xed\xfe"),
	}
	for _, want := range append(append([]target{}, targets...), wasmTarget) {
		name := want.GOOS + "/" + want.GOARCH
		if programs[name] == nil {
			t.Errorf("%s: the test has no program", name)
		}
		file := "documentdriver-1.2.3-" + want.GOOS + "-" + want.GOARCH
		if want.GOARCH == "wasm" {
			file += ".wasm"
		}
		if _, err := readProgram(t.TempDir(), "1.2.3", want); err == nil {
			t.Errorf("%s: want an error without the file", name)
		}
		for is, program := range programs {
			dir := t.TempDir()
			if err := os.WriteFile(filepath.Join(dir, file), program, 0o600); err != nil {
				t.Fatal(err)
			}
			got, err := readProgram(dir, "1.2.3", want)
			if is == name {
				if err != nil || !bytes.Equal(got, program) {
					t.Errorf("%s: %v", name, err)
				}
				continue
			}
			if err == nil || !strings.Contains(err.Error(), "the program for "+name+": ") || !strings.Contains(err.Error(), is) {
				t.Errorf("a program that is %s as the one for %s: %v", is, name, err)
			}
		}
	}
}
