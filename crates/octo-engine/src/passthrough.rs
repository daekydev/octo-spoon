use crate::engine::{Engine, EngineDecision};
use octo_core::{ApkInfo, Arch};

/// Engine used when guest architecture matches host architecture.
pub struct PassthroughEngine;

impl Engine for PassthroughEngine {
    fn name(&self) -> &'static str {
        "passthrough"
    }
    fn decide(&self, info: &ApkInfo, host: Arch) -> EngineDecision {
        if info.abis.contains(&host) {
            EngineDecision::Direct
        } else {
            EngineDecision::Unsupported
        }
    }
    fn describe(&self) -> &'static str {
        "Runs the guest APK directly without translation."
    }
}
