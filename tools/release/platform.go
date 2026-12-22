package main

import (
	"bytes"
	"debug/elf"
	"debug/macho"
	"errors"
	"fmt"
)

// checkPlatform checks that a program is one for t, by its header: a
// directory given with -programs may hold a file under another platform's
// name, and only a user of that platform would notice.
func checkPlatform(program []byte, t target) error {
	got, err := platformOf(program)
	if err != nil {
		return err
	}
	if want := t.GOOS + "/" + t.GOARCH; got != want {
		return fmt.Errorf("it is a program for %s", got)
	}
	return nil
}

// platformOf returns the GOOS/GOARCH a program runs on, as its header says
// it: a 64-bit ELF file is for linux, a Mach-O file for darwin, and a
// WebAssembly module for wasip1.
func platformOf(program []byte) (string, error) {
	r := bytes.NewReader(program)
	switch {
	case bytes.HasPrefix(program, []byte("\x00asm")):
		return wasmTarget.GOOS + "/" + wasmTarget.GOARCH, nil
	case bytes.HasPrefix(program, []byte(elf.ELFMAG)):
		f, err := elf.NewFile(r)
		if err != nil {
			return "", fmt.Errorf("read its ELF header: %w", err)
		}
		switch f.Machine {
		case elf.EM_X86_64:
			return "linux/amd64", nil
		case elf.EM_AARCH64:
			return "linux/arm64", nil
		default:
			return "linux/" + f.Machine.String(), nil
		}
	case bytes.HasPrefix(program, []byte("\xcf\xfa\xed\xfe")):
		f, err := macho.NewFile(r)
		if err != nil {
			return "", fmt.Errorf("read its Mach-O header: %w", err)
		}
		switch f.Cpu {
		case macho.CpuAmd64:
			return "darwin/amd64", nil
		case macho.CpuArm64:
			return "darwin/arm64", nil
		default:
			return "darwin/" + f.Cpu.String(), nil
		}
	}
	return "", errors.New("it is no ELF, Mach-O or WebAssembly program")
}
