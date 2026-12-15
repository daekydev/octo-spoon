# OctoSpoon Architecture

## Goal
Run 64-bit Android apps on devices stuck on a 32-bit OS, using as little
memory and CPU as possible, without a full emulator or second OS.

## Reality check
A 32-bit kernel cannot load or execute a 64-bit ELF. There is no native path.
OctoSpoon therefore classifies each APK (`octo-core::compat`) into one of:

1. **Native** - a library for the host ABI is present; run directly
   (passthrough, `octo-engine::PassthroughEngine`).
2. **JavaOnly** - no native libraries at all; pure Java/Kotlin bytecode runs
   on any ART, including a 32-bit one.
3. **NeedsTranslation** - 64-bit-only native libraries on a 32-bit host.
   Translation is NOT implemented in this build. Such apps cannot run their
   native code on a 32-bit device without a real 64->32 translator (none is
   available in open source for 32-bit hosts; OEM solutions such as Tango
   require root and a specific ROM).
4. **Unsupported** - architecture mismatch with no fallback.

The decision is exposed to the app via `OctoNative.compatibility(path)`.

## Working execution backend
`octo-engine::interpreter` contains a real AArch64 (ARM64) interpreter that
decodes and executes a useful subset of AArch64 (MOVZ/MOVK/MOVN, ADD/SUB,
AND/ORR/EOR, ADR/ADRP, LDR/STR, B/BL/BR/BLR/RET, B.cond, CBZ/CBNZ, SVC
for write/exit, NOP). It loads and runs ELF64 binaries in a guest address
space. It is an interpreter (slow but small and portable); a dynarec can
replace the inner loop later. Verified by `cargo test` (runs a "Hello"
program and an arithmetic/branch program).

## Crates
- `octo-core`: APK/ELF inspection, arch detection, memory budget,
  compatibility classifier.
- `octo-engine`: engine decision logic, translator interface, AArch64
  interpreter, `run_elf`/`load_elf`.
- `octo-android`: JNI bridge consumed by the Kotlin app.

## Memory budget
OctoSpoon targets at most 25% of total RAM for its own working set
(`MemoryBudget`), leaving the rest for the guest app. On a 4 GB device that
is about 1 GB.

## Build
APKs are built in GitHub Actions (see `.github/workflows/build.yml`).