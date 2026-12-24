"""Puts a built program together with everything it needs into one release file.

assemble.py SYSTEM PROGRAM [DLSS_SDK]

SYSTEM is linux, windows or macos; PROGRAM is the built program for it. With the NVIDIA DLSS SDK
given (docs/DLSS.md), its library and NVIDIA's terms go along. The result is in target/package/:

  linux    devilish-VERSION-linux-x86_64.tar.gz
  windows  devilish-VERSION-windows-x86_64.zip
  macos    the folder devilish-VERSION-macos/ with Devilish.app; the release workflow signs the
           app and turns the folder into a disk image (hdiutil runs only on a Mac)

Runs on all three systems with the plain Python library, from the top of the repository.
"""

import pathlib
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "tools" / "package"
TARGETS = {"linux": "x86_64-unknown-linux-gnu", "windows": "x86_64-pc-windows-msvc",
           "macos": "aarch64-apple-darwin"}
# NVIDIA's library for each system, inside the SDK.
DLSS = {"linux": "lib/Linux_x86_64/rel/libnvidia-ngx-dlss.so.*",
        "windows": "lib/Windows_x86_64/rel/nvngx_dlss.dll"}


def version():
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    return re.search(r'^version = "(.*)"', text, re.M).group(1)


def copy(source, folder):
    folder.mkdir(parents=True, exist_ok=True)
    if source.is_dir():
        shutil.copytree(source, folder / source.name, dirs_exist_ok=True)
    else:
        shutil.copy2(source, folder / source.name)


def documents(folder, system, sdk):
    """The words that go along: read-me, changes, licences, rules and credits."""
    docs = folder / "docs"
    for name in ("CHANGELOG.md", "LICENSE.md", "NOTICE.md"):
        copy(ROOT / name, folder)
    readme = (PACKAGE / "README.txt").read_text(encoding="utf-8")
    newline = "\r\n" if system == "windows" else "\n"
    (folder / "README.txt").write_bytes(readme.replace("\n", newline).encode())
    for name in ("GAMEPLAY.md", "CREDITS.md", "fighters"):
        copy(ROOT / "docs" / name, docs)
    features = "devilish_game/dlss" if sdk else ""
    # UTF-8 throughout: Windows otherwise writes and reads its own code page, which lacks
    # characters of the licence texts.
    licences = subprocess.run([sys.executable, "-I", "-X", "utf8", str(PACKAGE / "licences.py"),
                               TARGETS[system], features],
                              capture_output=True, encoding="utf-8", cwd=ROOT)
    if licences.returncode:
        sys.exit(f"licences.py failed:\n{licences.stderr}")
    (docs / "LICENCES.txt").write_text(licences.stdout, encoding="utf-8")
    if sdk:
        # NVIDIA's terms, apart from ours.
        nvidia = docs / "NVIDIA-DLSS"
        for name in ("README.txt", "NOTICES.txt"):
            copy(PACKAGE / "dlss" / name, nvidia)
        copy(sdk / "LICENSE.txt", nvidia)


def icns(png, path):
    """A macOS icon holding the 512 pixel picture as PNG; macOS scales it for the other sizes."""
    data = png.read_bytes()
    entry = b"ic09" + struct.pack(">I", 8 + len(data)) + data
    path.write_bytes(b"icns" + struct.pack(">I", 8 + len(entry)) + entry)


def app(folder, program, number):
    """Devilish.app: the program in Contents/MacOS, the assets in Contents/Resources."""
    contents = folder / "Devilish.app" / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    shutil.copy2(program, contents / "MacOS" / "devilish")
    (contents / "MacOS" / "devilish").chmod(0o755)
    copy(ROOT / "assets", contents / "Resources")
    icns(ROOT / "assets" / "ui" / "icon.png", contents / "Resources" / "devilish.icns")
    plist = (PACKAGE / "macos" / "Info.plist").read_text(encoding="utf-8").replace("VERSION", number)
    (contents / "Info.plist").write_text(plist, encoding="utf-8")


def main():
    system, program = sys.argv[1], pathlib.Path(sys.argv[2])
    sdk = pathlib.Path(sys.argv[3]) if len(sys.argv) > 3 and sys.argv[3] else None
    if system not in TARGETS:
        sys.exit(f"unknown system {system}")
    number = version()
    work = ROOT / "target" / "package"
    name = f"devilish-{number}-{system}" + ("" if system == "macos" else "-x86_64")
    folder = work / name
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)

    if system == "macos":
        app(folder, program, number)
    else:
        copy(program, folder)
        copy(ROOT / "assets", folder)
        if sdk:
            for library in sdk.glob(DLSS[system]):
                copy(library, folder)
    documents(folder, system, sdk)

    if system == "linux":
        with tarfile.open(work / f"{name}.tar.gz", "w:gz") as archive:
            archive.add(folder, arcname=name)
        print(work / f"{name}.tar.gz")
    elif system == "windows":
        with zipfile.ZipFile(work / f"{name}.zip", "w", zipfile.ZIP_DEFLATED) as archive:
            for path in sorted(folder.rglob("*")):
                archive.write(path, pathlib.Path(name) / path.relative_to(folder))
        print(work / f"{name}.zip")
    else:
        print(folder)


if __name__ == "__main__":
    main()
