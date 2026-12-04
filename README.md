# FtCube

[![Android APK](https://github.com/azziz1601/FtCube/actions/workflows/android.yml/badge.svg)](https://github.com/azziz1601/FtCube/actions/workflows/android.yml)

FtCube is a from-scratch GameCube emulator project written in Rust, with an Android
shell and APK builds produced by GitHub Actions.

**Current status: bootstrap / foundation, not a playable emulator.** The first APK
proves the Rust-to-Android pipeline and includes a real GameCube disc-header parser
plus a small CPU/memory self-test. CPU JIT, DSP, and the Vulkan GX renderer are the
next milestones.

## Target

- Device class: Helio G99, arm64, 8 GB RAM, Vulkan 1.1
- Primary game: Conflict: Desert Storm 2 (GameCube)
- Primary metric: average FPS, compared with Dolphin on the same device and scene
- Quality gate: game playable without visible corruption

## What is in this repository

```text
crates/
  ftcube-core/     Emulator facade, versioning, self-test
  ftcube-cpu/      PowerPC Gekko interpreter foundation
  ftcube-mem/      24 MB MEM1 + 16 MB ARAM, big-endian access
  ftcube-disc/     GameCube disc-header parser
  ftcube-android/  JNI cdylib consumed by the Android APK
android/           Java Android shell (UI only; core is Rust)
.github/workflows/ CI: Rust tests + Android APK artifact
docs/              Architecture, roadmap, benchmark plan
```

The emulator core does **not** contain or bundle game ROMs, BIOS images, keys, or
copyrighted assets. Supply your own legally dumped disc when testing.

## Build locally

### Rust tests

```bash
cargo test --workspace
```

### Android APK

Prerequisites:

- Rust with `aarch64-linux-android` and `x86_64-linux-android` targets
- Android SDK + NDK
- `cargo-ndk`
- JDK 17 and Gradle 8.7

```bash
cargo ndk --platform 26 -t arm64-v8a -t x86_64 \
  -o android/app/src/main/jniLibs \
  build --release -p ftcube-android

cd android
gradle :app:assembleDebug
```

APK: `android/app/build/outputs/apk/debug/app-debug.apk`

## CI

Every push to `main` and every manual dispatch runs:

1. `cargo test --workspace`
2. Rust cross-compilation for Android
3. Gradle `assembleDebug`
4. Upload of the installable debug APK as the `FtCube-debug-apk` artifact

## Roadmap

See [docs/ROADMAP.md](docs/ROADMAP.md). The near-term goal is to boot and run the
primary test game correctly before attempting to beat Dolphin's average FPS.

## License

MIT. No third-party emulator source code is copied into this repository.
