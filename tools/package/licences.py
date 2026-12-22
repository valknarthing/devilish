"""Prints the licences of all Rust libraries in the program: licences.py TARGET [FEATURES]"""

import json
import pathlib
import subprocess
import sys

meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", sys.argv[1]]
    + (["--features", sys.argv[2]] if len(sys.argv) > 2 and sys.argv[2] else []),
    check=True, capture_output=True, text=True).stdout)
packages = {package["id"]: package for package in meta["packages"]}
nodes = {node["id"]: node for node in meta["resolve"]["nodes"]}
# Only what is part of the program, not what builds or tests it.
start = next(p["id"] for p in meta["packages"] if p["name"] == "devilish_game")
used, waiting = set(), [start]
while waiting:
    current = waiting.pop()
    if current in used:
        continue
    used.add(current)
    waiting += [dep["pkg"] for dep in nodes[current]["deps"]
                if any(kind["kind"] is None for kind in dep["dep_kinds"])]

texts, lines = {}, []
for package in sorted((packages[i] for i in used), key=lambda p: (p["name"], p["version"])):
    # Our own crates; patched libraries in patches/ are listed like the others.
    if package["id"] in meta["workspace_members"]:
        continue
    name = f"{package['name']} {package['version']}"
    lines.append(f"{name}: {package['license'] or 'see below'}")
    folder = pathlib.Path(package["manifest_path"]).parent
    for file in sorted(folder.iterdir()):
        if file.is_file() and file.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")):
            text = file.read_text(errors="replace").strip()
            texts.setdefault(text, []).append(name)

print("Devilish contains these Rust libraries:\n")
print("\n".join(lines))
for text, names in texts.items():
    print("\n" + "=" * 80)
    print(", ".join(names) + "\n")
    print(text)
