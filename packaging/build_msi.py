"""Compatibility entry point. Keep a single MSI version and upgrade identity."""
import sys
from pathlib import Path

if __package__:
    from .build_windowsos_msi import build
else:
    from build_windowsos_msi import build


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())

