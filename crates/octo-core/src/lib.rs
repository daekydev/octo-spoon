pub mod apk;
pub mod arch;
pub mod compat;
pub mod elf;
pub mod error;
pub mod memory;

pub use apk::{inspect_apk, inspect_apk_bytes, ApkInfo};
pub use arch::Arch;
pub use compat::{classify, CompatibilityReport, RunPath};
pub use elf::detect_elf_arch;
pub use error::{OctoError, Result};
pub use memory::MemoryBudget;
