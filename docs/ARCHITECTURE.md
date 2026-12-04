# Architecture

## Product boundary

- **Rust**: emulation core, CPU/CPU JIT, memory, GPU translation, DSP, disc.
- **Android Java shell**: activity, file picker, lifecycle, surface handoff, input UI.
- **JNI**: narrow C ABI between the shell and the core.
- **Vulkan 1.1**: required renderer target for the Helio G99 / Mali-G57 class device.

The UI language is not performance-critical. The emulation core is Rust.

## Core modules

```text
ftcube-core
  Emulator facade, versioning, self-test
ftcube-cpu
  Gekko registers and interpreter; ARM64 JIT later
ftcube-mem
  24 MiB MEM1, 16 MiB ARAM, big-endian access
ftcube-disc
  GameCube disc header and ISO/GCM access
ftcube-android
  cdylib and JNI exports
```

## JNI contract

Current exports on `com.ftcube.app.MainActivity`:

```text
nativeCoreVersion() -> String
nativeInspectDisc(fd: int) -> String
nativeSelfTest() -> String
```

`nativeInspectDisc` takes ownership of a detached Android file descriptor, reads the
first 0x400 bytes, parses the disc header, and closes the descriptor.

## Rendering plan

The GameCube GPU (Flipper) is not a Vulkan device. The eventual renderer must:

1. Decode GX command streams.
2. Translate TEV stages and texture state to SPIR-V pipelines.
3. Implement EFB/XFB behavior, blending, depth, and render-to-texture.
4. Cache pipelines and shaders on disk for Mali-G57 startup/scene changes.
5. Keep Vulkan API usage at 1.1; do not rely on Vulkan 1.2/1.3 features.

## Threading plan

- UI thread: Android lifecycle and surface only.
- Emulation thread: CPU, memory, GX command processing.
- Audio thread: DSP output.
- Compile/I/O workers: shader compilation and disc reads.
- No unbounded locks in the CPU/GPU hot path.

## Accuracy policy

The target is **playable without visible corruption**, not cycle-perfect
emulation. Keep CPU semantics, memory endianness, and GX rendering correct enough
that the primary game has no visible texture/geometry/HUD corruption. Use HLE where
it preserves visible behavior; keep LLE fallbacks for audio and debugging.

## Safety

`unsafe` is allowed only at clearly documented boundaries: JNI, executable memory
for JIT, fastmem/page protection, and raw Vulkan handles. Safe Rust owns the rest
of the core.
