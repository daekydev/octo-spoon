/// CPU architecture of a native binary or an APK.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub enum Arch {
    Arm32,
    Arm64,
    X86,
    X86_64,
    Unknown,
}

impl Arch {
    pub fn is_64bit(self) -> bool {
        matches!(self, Arch::Arm64 | Arch::X86_64)
    }

    pub fn abi_dir(self) -> &'static str {
        match self {
            Arch::Arm32 => "armeabi-v7a",
            Arch::Arm64 => "arm64-v8a",
            Arch::X86 => "x86",
            Arch::X86_64 => "x86_64",
            Arch::Unknown => "unknown",
        }
    }

    pub fn from_abi_dir(dir: &str) -> Self {
        match dir {
            "armeabi" | "armeabi-v7a" => Arch::Arm32,
            "arm64-v8a" => Arch::Arm64,
            "x86" => Arch::X86,
            "x86_64" => Arch::X86_64,
            _ => Arch::Unknown,
        }
    }

    /// Detect the architecture of the device we are running on.
    pub fn host() -> Self {
        // Android reports via ro.product.cpu.abi; here we fall back to compile-time.
        #[cfg(target_arch = "aarch64")]
        {
            Arch::Arm64
        }
        #[cfg(target_arch = "arm")]
        {
            Arch::Arm32
        }
        #[cfg(target_arch = "x86_64")]
        {
            Arch::X86_64
        }
        #[cfg(target_arch = "x86")]
        {
            Arch::X86
        }
        #[cfg(not(any(
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "x86_64",
            target_arch = "x86"
        )))]
        {
            Arch::Unknown
        }
    }
}
