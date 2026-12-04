# FtCube roadmap

## Status

| Area | State |
|---|---|
| Rust workspace | Bootstrap |
| GameCube disc header | Implemented and tested |
| MEM1 / ARAM | Basic big-endian memory implemented |
| PowerPC interpreter | Small instruction subset |
| PowerPC ARM64 JIT | Not started |
| DSP audio | Not started |
| Flipper GX / Vulkan | Not started |
| Android shell | Working APK shell |
| CI APK build | GitHub Actions |
| Playable GameCube game | Not yet |

The current APK is intentionally an engineering foundation. It is not a playable
GameCube emulator, and no performance claim against Dolphin is valid yet.

## Milestones

### M0 — Baseline and target capture

- Verify the exact GameCube release/region of Conflict: Desert Storm 2.
- Record Dolphin on the Helio G99: Vulkan 1.1, native resolution, fixed scene,
  sustained average FPS, screenshots.
- Record device Vulkan capabilities and thermal behavior.
- Decide the no-visible-corruption quality gate.

Exit: baseline document and repeatable benchmark scene.

### M1 — Android/Rust pipeline

- Rust `cdylib` for `arm64-v8a`.
- JNI API and lifecycle.
- Native library packaged into a debug APK.
- GitHub Actions artifact.

Exit: installable APK with Rust core version and disc header inspection.

### M2 — CPU and memory

- Complete PowerPC Gekko interpreter coverage used by the test game.
- Trace comparison against a reference.
- HLE boot path decision.
- Memory map, MMIO, DMA, and timing policy.

Exit: deterministic CPU tests and stable boot into the game's early code.

### M3 — ARM64 JIT

- Basic block discovery.
- Register allocation and block cache.
- Branch linking and memory access fast path.
- Interpreter fallback and invalidation.

Exit: JIT matches interpreter on tests and improves CPU-bound performance.

### M4 — Vulkan GX renderer

- Vulkan 1.1 device/swapchain path.
- EFB/XFB output.
- GX state and TEV shader translation.
- Texture formats, blending, depth/stencil, EFB copies.
- Shader/pipeline cache.

Exit: game scenes render without visible corruption on the target device.

### M5 — DSP and disc

- HLE DSP audio path with LLE fallback.
- ISO/GCM and compressed disc images.
- Android storage access and memory card handling.

Exit: audio and game flow remain stable.

### M6 — Performance and release

- Profile on Helio G99.
- Thread priority/affinity and shader compilation strategy.
- Dynamic resolution/frame pacing only where visually acceptable.
- Benchmark average FPS against Dolphin on the same scene/settings.
- Regression suite and APK release automation.

Exit: playable game, no visible corruption, and measured performance result. A
Dolphin-beating result is a goal, not a guarantee.
