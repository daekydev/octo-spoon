# OctoSpoon Architecture

## Goal
Run 64-bit Android apps on devices stuck on a 32-bit OS, using as little
memory and CPU as possible, without a full emulator.

## Reality check
A 32-bit kernel cannot load or execute a 64-bit ELF. There is no native path.
OctoSpoon therefore:

1. Inspects the APK (Rust, `octo-core`).
2. If the host architecture is present in the APK, runs it directly
   (passthrough, `octo-engine::PassthroughEngine`).
3. Otherwise uses a pluggable translator (`Translator` trait) to convert
   64-bit guest blocks into 32-bit host code. The default backend is a no-op
   stub; a real dynarec can be wired without changing callers.

## Crates
- `octo-core`: APK/ELF inspection, arch detection, memory budget.
- `octo-engine`: engine decision logic and translator interface.
- `octo-android`: JNI bridge consumed by the Kotlin app.

## Memory budget
OctoSpoon targets at most 25% of total RAM for its own working set
(`MemoryBudget`), leaving the rest for the guest app. On a 4 GB device that
is about 1 GB.

## Build
APKs are built in GitHub Actions (see `.github/workflows/build.yml`).
