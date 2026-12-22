"""python -m documentdriver: run the documentdriver program with these arguments.

The program replaces this process, so its output, its exit code and its
signals are the program's own, as if documentdriver had been run directly.
"""

import os
import sys
from typing import NoReturn

from . import binary


def main() -> NoReturn:
    """Replace this process with the documentdriver program and sys.argv[1:]."""
    path = binary()
    os.execv(path, [path] + sys.argv[1:])


if __name__ == "__main__":
    main()
