#!/usr/bin/env python3
"""Create a launcher update zip that keeps Unix executable permissions.

The updater extracts the zip and applies the Unix mode stored in the archive
entry. Building the package on a system without the `zip` command therefore
must not lose the executable bit of the launcher and the updater.
"""

from __future__ import annotations

import argparse
import os
import stat
import sys
import zipfile
from pathlib import Path


def archive_entry(path: Path) -> zipfile.ZipInfo:
    """A zip entry with the Unix mode of the source file."""
    info = zipfile.ZipInfo(path.name)
    info.compress_type = zipfile.ZIP_DEFLATED
    # The updater reads the mode only for entries marked as Unix.
    info.create_system = 3
    mode = stat.S_IMODE(path.stat().st_mode)
    info.external_attr = (stat.S_IFREG | mode) << 16
    return info


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, help="path of the zip to write")
    parser.add_argument("files", nargs="+", help="files to put at the archive root")
    args = parser.parse_args()

    output = Path(args.output)
    output.parent.mkdir(parents=True, exist_ok=True)

    with zipfile.ZipFile(output, "w") as archive:
        for name in args.files:
            path = Path(name)
            if not path.is_file():
                print(f"missing file: {path}", file=sys.stderr)
                return 1
            archive.writestr(archive_entry(path), path.read_bytes())

    print(f"update package: {output} ({output.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
