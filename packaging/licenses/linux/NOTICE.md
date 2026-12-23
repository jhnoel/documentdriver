# The C library in the Linux programs

The `documentdriver` programs for Linux contain, linked statically and
unchanged:

- **The GNU C Library (glibc)**, version 2.31-0ubuntu9.18 of Ubuntu 20.04.
  Copyright (C) the Free Software Foundation, Inc. and others. It and its use
  are covered by the GNU Lesser General Public License, version 2.1 or later
  (`LGPL-2.1.txt`); `glibc-LICENSES.txt` has the notices of parts under other
  terms.
- **libgcc and gcc's start files**, version 9.4.0-1ubuntu1~20.04.2 of Ubuntu
  20.04. Copyright (C) the Free Software Foundation, Inc. They are under the GNU
  General Public License, version 3 or later (`GPL-3.0.txt`), with the GCC
  Runtime Library Exception, version 3.1 (`GCC-exception-3.1.txt`).

The programs for other systems do not contain them.

## The source of glibc

It comes with every documentdriver release, beside the programs, as the
three files below, and from Ubuntu at
<https://archive.ubuntu.com/ubuntu/pool/main/g/glibc/>:

- `glibc_2.31.orig.tar.xz`
- `glibc_2.31-0ubuntu9.18.debian.tar.xz`
- `glibc_2.31-0ubuntu9.18.dsc`

## Using another glibc

The source of documentdriver is at
<https://github.com/jhnoel/documentdriver>, under the Apache License 2.0. To link
the program with a glibc you changed, check out the release's tag and, in
`tools/rust-release.sh`, make the function `glibc` print a directory of yours. It
needs the files that function takes from Ubuntu's packages. Then run
`tools/rust-release.sh VERSION OUT linux-amd64` or `linux-arm64`. You may modify
the program for your own use and reverse engineer it to debug such changes.
