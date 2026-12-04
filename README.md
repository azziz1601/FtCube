# FtCube

[![Android APK](https://github.com/azziz1601/FtCube/actions/workflows/android.yml/badge.svg)](https://github.com/azziz1601/FtCube/actions/workflows/android.yml)

FtCube is an experimental GameCube emulator project written in Rust, with an
Android shell and APK builds produced by GitHub Actions.

**Current status: experimental.** FtCube builds on the mature Rust GameCube core
Gecko (GPL-3.0-or-later, pinned as a submodule) with its Cranelift JIT, Solstice
IPL HLE apploader, and a Vulkan backend, plus an Android `SurfaceView`/JNI shell.
It can boot a user-supplied GameCube disc and render it; it has **not** been
verified on Conflict: Desert Storm 2, there is no audio sink yet, and no
Dolphin-comparable FPS has been measured. No ROMs/BIOS/keys are bundled.

## Target

- Device class: Helio G99, arm64, 8 GB RAM, Vulkan 1.1
- Primary game: Conflict: Desert Storm 2 (GameCube)
- Primary metric: average FPS, compared with Dolphin on the same device and scene
- Quality gate: game playable without visible corruption

## What is in this repository

```text
crates/
  ftcube-core/     Emulator facade, versioning, self-test
  ftcube-cpu/      PowerPC Gekko interpreter foundation (fallback self-test core)
  ftcube-mem/      24 MB MEM1 + 16 MB ARAM, big-endian access
  ftcube-disc/     GameCube disc-header parser
  ftcube-android/  JNI cdylib consumed by the Android APK
third_party/gecko/ Mature Rust GameCube core used for boot/JIT/render (GPL-3.0)
patches/           Local Android patches applied to Gecko in CI (W^X JIT arena)
android/           Java Android shell (UI only; core is Rust)
.github/workflows/ CI: Rust tests + Android APK artifact
docs/              Architecture, roadmap, benchmark plan
```

The emulator core does **not** contain or bundle game ROMs, BIOS images, keys, or
copyrighted assets. Supply your own legally dumped disc when testing.

## Builds

Do not build the APK locally. Rust tests and the Android APK are built in
GitHub Actions (`.github/workflows/android.yml`); artifacts are uploaded as
`FtCube-debug-apk`.

Rust unit tests can still be run for the host-side core crates:

```bash
cargo test -p ftcube-core -p ftcube-cpu -p ftcube-mem -p ftcube-disc
```

APK artifact name in CI: `FtCube-debug-apk`; inside the artifact the file is
`app-debug.apk`.

## CI

Every push to `main` and every manual dispatch runs:

1. `cargo test -p ftcube-core -p ftcube-cpu -p ftcube-mem -p ftcube-disc`
2. Rust cross-compilation for Android
3. Gradle `assembleDebug`
4. Upload of the installable debug APK as the `FtCube-debug-apk` artifact

## Roadmap

See [docs/ROADMAP.md](docs/ROADMAP.md). The near-term goal is to boot and run the
primary test game correctly before attempting to beat Dolphin's average FPS.

## License

GPL-3.0-or-later. The pinned Gecko GameCube core is GPL-3.0-or-later;
this repository replaces its JIT arena with an Android-compatible version and
applies no other changes. No game ROMs, BIOS images, keys, or copyrighted assets
are bundled; provide your own legally dumped disc.
