"""Check a built exe: one file with an icon, version info and an application manifest.

Usage: python -I check_exe.py EXE VERSION TEXT...   (every TEXT must be in the manifest)
Prints what it finds, also which DLLs the exe needs from the system; exit code 1 if a part is missing.
"""

import pathlib
import struct
import sys


class Pe:
    def __init__(self, data):
        self.data = data
        start = self.u32(0x3C)
        if data[:2] != b"MZ" or data[start : start + 4] != b"PE\0\0":
            raise ValueError("not a Windows program")
        sections, optional_size = self.u16(start + 6), self.u16(start + 20)
        optional = start + 24
        self.subsystem = self.u16(optional + 68)
        self.directories = [self.u32(optional + 112 + 8 * i) for i in range(16)]
        first = optional + optional_size
        self.sections = [struct.unpack_from("<4I", data, first + 40 * i + 8) for i in range(sections)]

    def u16(self, at):
        return struct.unpack_from("<H", self.data, at)[0]

    def u32(self, at):
        return struct.unpack_from("<I", self.data, at)[0]

    def offset(self, rva):
        for size, address, raw_size, raw in self.sections:
            if address <= rva < address + max(size, raw_size):
                return rva - address + raw
        raise ValueError(f"address {rva:#x} is in no section")

    def dlls(self):
        """The DLLs that must be there when the program starts."""
        found, at = [], self.offset(self.directories[1]) if self.directories[1] else None
        while at is not None and self.u32(at + 12):
            name = self.offset(self.u32(at + 12))
            found.append(self.data[name : self.data.index(b"\0", name)].decode("ascii").lower())
            at += 20
        return sorted(set(found))

    def resources(self):
        """Resource type number -> the data of its entries."""
        found = {}
        if not self.directories[2]:
            return found
        root = self.offset(self.directories[2])

        def walk(at, kind):
            for i in range(self.u16(at + 12) + self.u16(at + 14)):
                name, to = self.u32(at + 16 + 8 * i), self.u32(at + 20 + 8 * i)
                key = name if kind is None else kind
                if to & 0x80000000:
                    walk(root + (to & 0x7FFFFFFF), key)
                else:
                    start = self.offset(self.u32(root + to))
                    found.setdefault(key, []).append(self.data[start : start + self.u32(root + to + 4)])

        walk(root, None)
        return found


def problems(pe, version, texts):
    """What is missing, as sentences."""
    resources, missing = pe.resources(), []
    if pe.subsystem != 2:
        missing.append(f"subsystem is {pe.subsystem}, not 2 (window program)")
    if not resources.get(3) or not resources.get(14):
        missing.append("no icon")
    info = b"".join(resources.get(16, []))
    if version.encode("utf-16-le") not in info:
        missing.append(f"version info without {version}")
    manifests = resources.get(24, [])
    if len(manifests) != 1:
        missing.append(f"{len(manifests)} manifests instead of 1")
    for text in texts:
        if text.encode() not in b"".join(manifests):
            missing.append(f"manifest without {text}")
    return missing


def main(args):
    if len(args) < 2:
        print(__doc__)
        return 2
    path = pathlib.Path(args[0])
    pe = Pe(path.read_bytes())
    print(f"{path.name}: {path.stat().st_size} bytes, resource types {sorted(pe.resources())}")
    print("needs:", ", ".join(pe.dlls()))
    missing = problems(pe, args[1], args[2:])
    for line in missing:
        print("MISSING:", line)
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
