#!/usr/bin/env bash
# Make a folder of MSVC-named import libraries from MinGW-w64, so that Blood can link Windows
# programs on Linux. Usage: mingw-libs.sh <new dir>
set -euo pipefail

out=${1:?usage: mingw-libs.sh <new dir>}
mingw=/usr/x86_64-w64-mingw32/lib
gcc_dir=$(dirname "$(x86_64-w64-mingw32-gcc -print-libgcc-file-name)")
mkdir -- "$out"
cd -- "$out"

for lib in "$mingw"/lib*.a; do
    name=$(basename "$lib" .a)
    ln -s "$lib" "${name#lib}.lib"
done
rm msvcrt.lib

# What MSVC's startup library has and MinGW names differently.
cat > shim.s <<'S'
	.text
	.globl __chkstk
__chkstk:
	jmp ___chkstk_ms
	.data
	.globl _fltused
_fltused:
	.long 0x9875
	.section .drectve,"yn"
	.ascii " /ALTERNATENAME:__image_base__=__ImageBase"
S
clang --target=x86_64-pc-windows-msvc -c shim.s -o shim.o

llvm-ar -M <<M
CREATE msvcrt.lib
ADDMOD $mingw/crt2.o
ADDMOD shim.o
ADDLIB $mingw/libmingw32.a
ADDLIB $mingw/libmingwex.a
ADDLIB $gcc_dir/libgcc.a
SAVE
END
M
# These have nothing that is still missing, but the linker is asked for them.
for name in vcruntime legacy_stdio_definitions oldnames; do llvm-ar rc "$name.lib"; done
