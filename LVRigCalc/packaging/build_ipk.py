"""Builds an opkg package (.ipk) of LVRigCalc for NI Linux RT.

Usage:
    python packaging/build_ipk.py --library <liblvrigcalc.so> --arch x64|armv7 [--out dist]

The package installs the library as /usr/local/lib/liblvrigcalc.so (the name used in
the Call Library Function Node) and runs ldconfig after install and removal.
On the controller:  opkg install lvrigcalc_<version>_<arch>.ipk

Format: an ar archive with debian-binary, control.tar.gz and data.tar.gz (what opkg
expects). Standard library only, reproducible (fixed timestamps and owners).
"""

import argparse
import gzip
import io
import os
import re
import tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
# opkg architecture names used by NI Linux RT feeds.
ARCHITECTURES = {
    "x64": "core2-64",          # cRIO-903x/904x/905x, PXI, IC, x64 Linux RT targets
    "armv7": "cortexa9-vfpv3",  # cRIO-906x, sbRIO, myRIO (ARMv7)
}
INSTALL_PATH = "usr/local/lib/liblvrigcalc.so"
MTIME = 1_700_000_000  # fixed timestamp: same input gives the same package

POSTINST = """#!/bin/sh
# Make the new library visible to the dynamic linker (LabVIEW RT loads it by name).
ldconfig || true
"""
POSTRM = """#!/bin/sh
ldconfig || true
"""


def crate_version():
    with open(os.path.join(HERE, "..", "Cargo.toml"), encoding="utf-8") as file:
        return re.search(r'^version\s*=\s*"([^"]+)"', file.read(), re.M).group(1)


def tar_gz(files):
    """files: list of (path inside archive, bytes, mode). Returns .tar.gz bytes."""
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.GNU_FORMAT) as tar:
        directories = sorted({os.path.dirname(path) for path, _, _ in files} - {""})
        for directory in _with_parents(directories):
            info = tarfile.TarInfo("./" + directory)
            info.type, info.mode, info.mtime = tarfile.DIRTYPE, 0o755, MTIME
            tar.addfile(info)
        for path, data, mode in files:
            info = tarfile.TarInfo("./" + path)
            info.size, info.mode, info.mtime = len(data), mode, MTIME
            tar.addfile(info, io.BytesIO(data))
    compressed = io.BytesIO()
    with gzip.GzipFile(fileobj=compressed, mode="wb", mtime=MTIME) as gz:
        gz.write(raw.getvalue())
    return compressed.getvalue()


def _with_parents(directories):
    out = set()
    for directory in directories:
        parts = directory.split("/")
        out.update("/".join(parts[:i]) for i in range(1, len(parts) + 1))
    return sorted(out)


def ar_archive(members):
    """members: list of (name, bytes). Common ar format, as used by .deb / .ipk."""
    out = io.BytesIO()
    out.write(b"!<arch>\n")
    for name, data in members:
        header = f"{name + '/':<16}{MTIME:<12}{0:<6}{0:<6}{'100644':<8}{len(data):<10}`\n"
        out.write(header.encode("ascii"))
        out.write(data)
        if len(data) % 2:
            out.write(b"\n")
    return out.getvalue()


def build(library, arch, out_dir):
    version = crate_version()
    with open(library, "rb") as file:
        binary = file.read()
    control = (
        f"Package: lvrigcalc\n"
        f"Version: {version}\n"
        f"Architecture: {ARCHITECTURES[arch]}\n"
        f"Maintainer: LVRigCalc\n"
        f"Section: libs\n"
        f"Priority: optional\n"
        f"Installed-Size: {(len(binary) + 1023) // 1024}\n"
        f"Description: Drivetrain test rig calculations for LabVIEW (power, efficiency,\n"
        f" gear ratios, gear detection, torque split). Installs {('/' + INSTALL_PATH)}.\n"
    )
    package = ar_archive([
        ("debian-binary", b"2.0\n"),
        ("control.tar.gz", tar_gz([
            ("control", control.encode(), 0o644),
            ("postinst", POSTINST.encode(), 0o755),
            ("postrm", POSTRM.encode(), 0o755),
        ])),
        ("data.tar.gz", tar_gz([(INSTALL_PATH, binary, 0o755)])),
    ])
    os.makedirs(out_dir, exist_ok=True)
    path = os.path.join(out_dir, f"lvrigcalc_{version}_{ARCHITECTURES[arch]}.ipk")
    with open(path, "wb") as file:
        file.write(package)
    print(f"Package written to {os.path.abspath(path)} ({len(package) // 1024} KB)")
    return path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--library", required=True)
    parser.add_argument("--arch", required=True, choices=sorted(ARCHITECTURES))
    parser.add_argument("--out", default="dist")
    args = parser.parse_args()
    build(args.library, args.arch, args.out)


if __name__ == "__main__":
    main()
