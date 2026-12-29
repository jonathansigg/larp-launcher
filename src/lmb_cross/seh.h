// Included before larp-gpu's seh_guard.c: it catches a crash of the graphics driver only when it
// takes the compiler for Microsoft's, but clang's __try works the same. The headers come first,
// because they do look at the compiler.
#include <stdint.h>
#include <windows.h>
#ifndef _MSC_VER
#define _MSC_VER 1900
#endif
