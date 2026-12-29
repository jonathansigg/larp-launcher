#!/bin/sh
# The C compiler for larp-more-better's Windows programs on Linux (src/lmb_build.rs writes it
# beside the two headers): clang with mingw-w64's headers. Its other name, `c++`, is clang++.
here=$(dirname "$0")
# larp-hle's build script takes any clang for clang-cl and hands it that one's flags; to
# another compiler it answers with its Opus decoder in Rust
if [ "$*" = --version ]; then
    echo "larp-launcher cc"
    exit
fi
set -- --target=x86_64-w64-mingw32 -fms-extensions "$@" # the latter for __try and __except
case $0 in *++) exec clang++ -include "$here/d3d12-extra.h" "$@" ;; esac
for arg; do
    case $arg in
        */seh_guard.c) exec clang -include "$here/seh.h" "$@" ;;
        # it has a macro of the name of a function that this header declares
        */libdeflate/*.c) exec clang -include stdlib.h "$@" ;;
    esac
done
exec clang "$@"
