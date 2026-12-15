# octo-spoon

OctoSpoon is a native (Rust) helper for Android devices stuck on a 32-bit OS.
It inspects a user-picked APK, reports its architectures, and routes execution
through a direct path when possible or a pluggable translator otherwise. It is
built to keep memory use low (target: <= 25% of RAM).

## Build
APKs are produced by GitHub Actions (`.github/workflows/build.yml`).

## Note
A 32-bit kernel cannot execute 64-bit binaries natively. See
`docs/ARCHITECTURE.md`.
