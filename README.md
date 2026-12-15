# octo-spoon

OctoSpoon is a native (Rust) helper for Android devices stuck on a 32-bit OS.

## What it does
- Inspects a user-picked APK and reports its architectures and whether it can
  run on the device (`Native`, `JavaOnly`, `NeedsTranslation`, `Unsupported`).
- Runs 32-bit and pure-Java/Kotlin 64-bit APKs directly (no translation).
- Runs ARM64 ELF64 binaries through a built-in AArch64 interpreter.
- Keeps memory use low (target: <= 25% of RAM).

## What it does NOT do
A 32-bit kernel cannot execute 64-bit native code. Shizuku does not change
this: it grants permissions, not bitness. OctoSpoon does not ship a 64->32
binary translator, and no open-source one exists for 32-bit hosts. APKs that
ship 64-bit-only native libraries cannot run that native code on a stock
32-bit-kernel device with this build.

To actually run 64-bit apps/games on such a device you need one of:
- root + a 64-bit kernel/ROM flash (device-specific), after which OctoSpoon
  runs them natively; or
- a translator/emulator (heavy; OctoSpoon's AArch64 interpreter is the first
  step and currently runs ELF64 binaries).

## Build
APKs are produced by GitHub Actions (`.github/workflows/build.yml`).

## Note
See `docs/ARCHITECTURE.md` for the compatibility model and limits.