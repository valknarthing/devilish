"""Packs a folder into archives below Gitea's limit of 100 MB per file.

split.py FOLDER zip|tar: writes FOLDER-part1ofN.zip and so on. Every part holds the same top
folder, so unpacking all parts into one place gives the complete game. Part 1 holds the program.
"""

import pathlib
import sys
import tarfile
import zipfile
import zlib

LIMIT = 95_000_000
folder = pathlib.Path(sys.argv[1])
kind = sys.argv[2]
files = sorted(p for p in folder.rglob("*") if p.is_file())
first = [p for p in files if p.parent == folder or "docs" in p.relative_to(folder).parts]
size = {p: len(zlib.compress(p.read_bytes(), 6)) for p in files}

parts = [first]
for path in sorted(set(files) - set(first), key=lambda p: (-size[p], p)):
    room = [part for part in parts if sum(size[p] for p in part) + size[path] <= LIMIT]
    if room:
        room[0].append(path)
    else:
        parts.append([path])

for number, part in enumerate(parts, 1):
    name = f"{folder}-part{number}of{len(parts)}.{'zip' if kind == 'zip' else 'tar.gz'}"
    names = sorted(part)
    if kind == "zip":
        with zipfile.ZipFile(name, "w", zipfile.ZIP_DEFLATED) as archive:
            for path in names:
                archive.write(path, path.relative_to(folder.parent))
    else:
        with tarfile.open(name, "w:gz") as archive:
            for path in names:
                archive.add(path, path.relative_to(folder.parent).as_posix())
    written = pathlib.Path(name).stat().st_size
    if written >= 99_000_000:
        sys.exit(f"{name} is too large: {written} bytes")
    print(f"{name}: {written // 1_000_000} MB")
