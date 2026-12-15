//! Dynamic binary translation for 64-bit guest code on a 32-bit host.
//!
//! IMPORTANT: A 32-bit kernel cannot load or execute a 64-bit ELF. There is no
//! "native" path for this. The only way to run 64-bit guest code on a 32-bit
//! system is to translate the instructions in userspace. OctoSpoon keeps this
//! behind the `Translator` trait so a real backend (e.g. a dynarec) can be
//! plugged in without changing the rest of the code.
//!
//! This module ships the interface and a no-op stub. Wiring a full dynarec is
//! a large, separate effort and is intentionally not faked here.

use crate::engine::EngineDecision;
use octo_core::{ApkInfo, Arch, Result};

pub trait Translator: Send + Sync {
    fn name(&self) -> &'static str;
    /// Translate a block of guest code. Returns translated host code bytes.
    fn translate_block(&self, guest: &[u8], from: Arch, to: Arch) -> Result<Vec<u8>>;
}

/// No-op translator used until a real backend is available.
pub struct NoopTranslator;

impl Translator for NoopTranslator {
    fn name(&self) -> &'static str {
        "noop"
    }
    fn translate_block(&self, _guest: &[u8], _from: Arch, _to: Arch) -> Result<Vec<u8>> {
        Err(octo_core::OctoError::UnsupportedArch(
            "no translator backend wired".into(),
        ))
    }
}

/// Engine that requires translation and reports whether a translator is ready.
pub struct TranslatingEngine<T: Translator> {
    pub translator: T,
}

impl<T: Translator> crate::engine::Engine for TranslatingEngine<T> {
    fn name(&self) -> &'static str {
        "translating"
    }
    fn decide(&self, info: &ApkInfo, host: Arch) -> EngineDecision {
        if info.abis.contains(&host) {
            EngineDecision::Direct
        } else if info.has_64bit && !host.is_64bit() {
            EngineDecision::Translate
        } else {
            EngineDecision::Unsupported
        }
    }
    fn describe(&self) -> &'static str {
        "Translates 64-bit guest code for a 32-bit host via a pluggable backend."
    }
}
