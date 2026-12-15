use crate::apk::ApkInfo;
use crate::arch::Arch;
use std::collections::BTreeSet;

/// How an APK can be made to run on a given host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunPath {
    /// A native library for the host ABI is present; run directly.
    Native,
    /// No native libraries at all; pure Java/Kotlin runs on any ART.
    JavaOnly,
    /// 64-bit-only native libraries on a 32-bit host; needs translation.
    /// Translation is NOT implemented in this build.
    NeedsTranslation,
    /// Cannot run on this host (architecture mismatch with no fallback).
    Unsupported,
}

impl RunPath {
    pub fn runnable(self) -> bool {
        matches!(self, RunPath::Native | RunPath::JavaOnly)
    }
}

#[derive(Debug, Clone)]
pub struct CompatibilityReport {
    pub host: Arch,
    pub abis: BTreeSet<Arch>,
    pub native_lib_count: usize,
    pub has_64bit: bool,
    pub has_32bit: bool,
    pub path: RunPath,
    pub reasons: Vec<String>,
}

impl CompatibilityReport {
    pub fn runnable(&self) -> bool {
        self.path.runnable()
    }
}

/// Classify an APK for a given host architecture.
pub fn classify(info: &ApkInfo, host: Arch) -> CompatibilityReport {
    let mut reasons = Vec::new();
    let path = if info.abis.contains(&host) {
        reasons.push(format!("host ABI {:?} present in APK", host));
        RunPath::Native
    } else if !info.has_64bit && !info.has_32bit {
        reasons.push("no native libraries; pure Java/Kotlin bytecode runs on any ART".into());
        RunPath::JavaOnly
    } else if info.has_64bit && !host.is_64bit() {
        reasons.push("APK ships 64-bit native libs but host is 32-bit".into());
        reasons.push("no open-source 64->32 translator is wired; native calls will fail".into());
        RunPath::NeedsTranslation
    } else if info.has_32bit && host.is_64bit() {
        // 32-bit libs on 64-bit host without 64-bit libs: Android's zygote32 handles it on mixed systems.
        reasons.push("32-bit libs on 64-bit host; works only on mixed-ABI (32+64) devices".into());
        RunPath::Unsupported
    } else {
        reasons.push(format!(
            "no compatible ABI: apk={:?}, host={:?}",
            info.abis, host
        ));
        RunPath::Unsupported
    };

    CompatibilityReport {
        host,
        abis: info.abis.clone(),
        native_lib_count: info.native_libs.len(),
        has_64bit: info.has_64bit,
        has_32bit: info.has_32bit,
        path,
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apk::ApkInfo;
    use crate::arch::Arch;
    use std::collections::BTreeSet;

    fn info(abis: &[Arch], libs: usize) -> ApkInfo {
        ApkInfo {
            entry_count: 10,
            native_libs: vec!["lib/x/lib.so".into(); libs],
            abis: abis.iter().copied().collect::<BTreeSet<_>>(),
            has_64bit: abis.iter().any(|a| a.is_64bit()),
            has_32bit: abis.iter().any(|a| !a.is_64bit()),
            strings: vec![],
            package_name: None,
        }
    }

    #[test]
    fn native_when_host_abi_present() {
        let r = classify(&info(&[Arch::Arm32], 1), Arch::Arm32);
        assert_eq!(r.path, RunPath::Native);
        assert!(r.runnable());
    }

    #[test]
    fn java_only_when_no_native_libs() {
        let r = classify(&info(&[], 0), Arch::Arm32);
        assert_eq!(r.path, RunPath::JavaOnly);
        assert!(r.runnable());
    }

    #[test]
    fn needs_translation_for_64_only_on_32_host() {
        let r = classify(&info(&[Arch::Arm64], 1), Arch::Arm32);
        assert_eq!(r.path, RunPath::NeedsTranslation);
        assert!(!r.runnable());
    }

    #[test]
    fn unsupported_for_abi_mismatch() {
        let r = classify(&info(&[Arch::X86], 1), Arch::Arm32);
        assert_eq!(r.path, RunPath::Unsupported);
        assert!(!r.runnable());
    }
}