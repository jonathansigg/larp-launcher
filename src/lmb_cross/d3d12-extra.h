// Included before every C++ file of larp-more-better's Windows build on Linux: flags of D3D12 that
// mingw-w64 11 (Ubuntu 24.04) does not know. In a newer one they have the same values.
#pragma once
#include <d3d12.h>
#define D3D12_HEAP_FLAG_HARDWARE_PROTECTED ((D3D12_HEAP_FLAGS)0x100)
#define D3D12_HEAP_FLAG_ALLOW_WRITE_WATCH ((D3D12_HEAP_FLAGS)0x200)
#define D3D12_HEAP_FLAG_ALLOW_SHADER_ATOMICS ((D3D12_HEAP_FLAGS)0x400)
