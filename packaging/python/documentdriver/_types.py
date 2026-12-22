"""Type aliases the SDK's signatures share (docs/python-sdk-design.md, section 3)."""

import os
import sys
from typing import IO, TYPE_CHECKING, Any, Mapping, Sequence, Union

# A path object. os.PathLike takes a subscript only from Python 3.9 on; no
# alias here is a string, so typing.get_type_hints works on every version.
if TYPE_CHECKING or sys.version_info >= (3, 9):
    PathObject = os.PathLike[str]
else:
    PathObject = os.PathLike

# A path to write to.
Path = Union[str, PathObject]

# Any JSON value. A field or result the program's tables give no narrower
# form for is typed Json: the program checks it, not the SDK.
Json = Union[None, bool, int, float, str, Sequence[Any], Mapping[str, Any]]

# Where a document comes from: a path (str or os.PathLike; a str is always
# a path, never content), the file's bytes, or a binary file object, read
# from its current position to its end.
Source = Union[str, PathObject, bytes, bytearray, memoryview, IO[bytes]]

# Text sent to the program: str is encoded as UTF-8, bytes go as given.
Text = Union[str, bytes]

# A file an operation names (pptx and vsdx `image`, pptx `svg`): its bytes,
# or a path to copy it from.
FileInput = Union[bytes, bytearray, memoryview, PathObject]

# Files for one call, by the plain file name the plan uses for each.
Files = Mapping[str, FileInput]
