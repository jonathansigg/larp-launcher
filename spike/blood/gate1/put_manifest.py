"""Replace the application manifest of an exe (Windows only). Blood 0.0.26 takes no manifest of our own.

Usage: python -I put_manifest.py EXE MANIFEST
"""

import ctypes
import pathlib
import sys
import time

RT_MANIFEST, FIRST_ID, ENGLISH = 24, 1, 0x0409  # where Blood puts its own, so that this replaces it


def replace(exe, manifest):
    api = ctypes.WinDLL("kernel32", use_last_error=True)
    api.BeginUpdateResourceW.argtypes = [ctypes.c_wchar_p, ctypes.c_int]
    api.BeginUpdateResourceW.restype = ctypes.c_void_p
    api.UpdateResourceW.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint16, ctypes.c_char_p, ctypes.c_uint32]
    api.EndUpdateResourceW.argtypes = [ctypes.c_void_p, ctypes.c_int]
    handle = api.BeginUpdateResourceW(str(exe), 0)
    if not handle:
        raise ctypes.WinError(ctypes.get_last_error())
    if not api.UpdateResourceW(handle, RT_MANIFEST, FIRST_ID, ENGLISH, manifest, len(manifest)):
        error = ctypes.WinError(ctypes.get_last_error())
        api.EndUpdateResourceW(handle, 1)
        raise error
    if not api.EndUpdateResourceW(handle, 0):
        raise ctypes.WinError(ctypes.get_last_error())


def main(args):
    if len(args) != 2:
        print(__doc__)
        return 2
    exe, manifest = pathlib.Path(args[0]).resolve(), pathlib.Path(args[1]).read_bytes()
    for left in range(4, -1, -1):  # a virus scanner may still hold the new file
        try:
            replace(exe, manifest)
            return 0
        except OSError as error:
            print(f"{exe.name}: {error}", file=sys.stderr)
            if left:
                time.sleep(3)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
