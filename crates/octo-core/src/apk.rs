use crate::arch::Arch;
use crate::error::Result;
use std::collections::BTreeSet;
use std::io::Read;
use zip::ZipArchive;

#[derive(Debug, Clone)]
pub struct ApkInfo {
    pub entry_count: usize,
    pub native_libs: Vec<String>,
    pub abis: BTreeSet<Arch>,
    pub has_64bit: bool,
    pub has_32bit: bool,
    pub strings: Vec<String>,
    pub package_name: Option<String>,
}

impl ApkInfo {
    pub fn needs_translation(&self, host: Arch) -> bool {
        // If host is 32-bit and apk only ships 64-bit libs, translation is needed.
        host.is_64bit() == false && self.has_64bit && !self.has_32bit
    }
}

pub fn inspect_apk<R: Read + std::io::Seek>(reader: R) -> Result<ApkInfo> {
    let mut zip = ZipArchive::new(reader)?;
    let mut native_libs = Vec::new();
    let mut abis: BTreeSet<Arch> = BTreeSet::new();
    let mut strings = Vec::new();
    let mut manifest_bytes: Option<Vec<u8>> = None;

    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        let name = file.name().to_string();
        if name.starts_with("lib/") {
            // lib/<abi>/libfoo.so
            let parts: Vec<&str> = name.split('/').collect();
            if parts.len() >= 3 {
                let abi = parts[1];
                let arch = Arch::from_abi_dir(abi);
                if arch != Arch::Unknown {
                    abis.insert(arch);
                    native_libs.push(name.clone());
                }
            }
        }
        if name == "AndroidManifest.xml" {
            let mut buf = Vec::new();
            file.read_to_end(&mut buf)?;
            manifest_bytes = Some(buf);
        }
    }

    let entry_count = zip.len();

    if let Some(mb) = &manifest_bytes {
        strings = read_string_pool(mb);
    }

    let package_name = guess_package_name(&strings);

    let has_64bit = abis.iter().any(|a| a.is_64bit());
    let has_32bit = abis.iter().any(|a| !a.is_64bit());

    Ok(ApkInfo {
        entry_count,
        native_libs,
        abis,
        has_64bit,
        has_32bit,
        strings,
        package_name,
    })
}

/// Best-effort extraction of strings from an Android binary XML string pool.
fn read_string_pool(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    // Find string pool chunk: type 0x001C0001
    // We scan for UTF-16 strings preceded by a length. Simpler: extract runs of printable ASCII/UTF-8? 
    // Binary XML string pool stores UTF-16LE. We'll scan for sequences of printable chars separated by nulls.
    // Heuristic: collect runs of bytes that are ASCII printable or common package chars.
    let mut buf = String::new();
    for &b in data {
        if (32..=126).contains(&b) || b == b'.' || b == b'_' || b == b'-' {
            buf.push(b as char);
        } else {
            if buf.len() >= 4 {
                out.push(buf.clone());
            }
            buf.clear();
        }
    }
    if buf.len() >= 4 {
        out.push(buf);
    }
    // dedup
    out.sort();
    out.dedup();
    out
}

fn guess_package_name(strings: &[String]) -> Option<String> {
    // A package name contains at least two dots and lowercase letters/digits.
    for s in strings {
        if s.matches('.').count() >= 2
            && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.')
            && s.len() > 5
        {
            return Some(s.clone());
        }
    }
    None
}

pub fn inspect_apk_bytes(bytes: &[u8]) -> Result<ApkInfo> {
    use std::io::Cursor;
    inspect_apk(Cursor::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_zip_is_error_or_empty() {
        // A minimal empty zip
        let bytes: &[u8] = &[];
        assert!(inspect_apk_bytes(bytes).is_err());
    }
}
