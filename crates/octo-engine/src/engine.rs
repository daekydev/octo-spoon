use octo_core::{ApkInfo, Arch};

/// What an engine decides to do with an APK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineDecision {
    /// Run directly (same architecture).
    Direct,
    /// Use the lightweight translation path.
    Translate,
    /// Cannot run on this device.
    Unsupported,
}

/// An execution engine for guest APKs.
pub trait Engine: Send + Sync {
    fn name(&self) -> &'static str;
    fn decide(&self, info: &ApkInfo, host: Arch) -> EngineDecision;
    fn describe(&self) -> &'static str;
}

/// Default engine: direct if arch matches, else translate if available.
pub struct DefaultEngine;

impl Engine for DefaultEngine {
    fn name(&self) -> &'static str {
        "default"
    }

    fn decide(&self, info: &ApkInfo, host: Arch) -> EngineDecision {
        if info.abis.contains(&host) {
            return EngineDecision::Direct;
        }
        if info.has_64bit && !host.is_64bit() {
            // Translation required. Only claim support if a translator is wired.
            return EngineDecision::Translate;
        }
        EngineDecision::Unsupported
    }

    fn describe(&self) -> &'static str {
        "Prefers direct execution; falls back to translation for 64-bit guest on 32-bit host."
    }
}
