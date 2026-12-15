use crate::arch::Arch;
use crate::error::{OctoError, Result};

/// Parse the ELF machine type from a byte slice. Returns the Arch.
pub fn detect_elf_arch(data: &[u8]) -> Result<Arch> {
    if data.len() < 20 {
        return Err(OctoError::InvalidApk("elf too short".into()));
    }
    // ELF magic
    if &data[0..4] != b"\x7fELF" {
        return Err(OctoError::InvalidApk("not an elf".into()));
    }
    let ei_class = data[4]; // 1 = 32-bit, 2 = 64-bit
    // machine field: offset 18 (32-bit) / 18 (64-bit) same offset in ehdr
    let machine = u16::from_le_bytes([data[18], data[19]]);
    let arch = match (ei_class, machine) {
        (1, 40) => Arch::Arm32,   // EM_ARM
        (2, 183) => Arch::Arm64,  // EM_AARCH64
        (1, 3) => Arch::X86,      // EM_386
        (2, 62) => Arch::X86_64,  // EM_X86_64
        _ => Arch::Unknown,
    };
    Ok(arch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_garbage() {
        assert!(detect_elf_arch(b"not an elf").is_err());
    }
}
