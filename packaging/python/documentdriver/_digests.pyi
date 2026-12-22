# The types of _digests.py, which tools/release writes into a wheel
# (tools/release/wheel.go, digestsModule). A source checkout has no
# _digests.py; _build.py is its one importer.
from typing import Dict, List

VERSION: str
DIGESTS: Dict[str, str]
TOOLS: List[str]
COMMANDS: List[str]
