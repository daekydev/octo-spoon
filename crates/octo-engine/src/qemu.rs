//! Optimized QEMU command builder for running a 64-bit Android guest
//! on a 32-bit host with minimal RAM.

/// Build an optimized QEMU command line for a 64-bit Android guest.
/// `ram_mb` is clamped to a safe minimum (512) and recommended (1024).
pub fn qemu_command(guest_image: &str, apk_path: Option<&str>, ram_mb: u32) -> String {
    let ram = ram_mb.clamp(512, 2048);
    let mut cmd = String::new();
    cmd.push_str("qemu-system-aarch64");
    cmd.push_str(" -machine virt");
    cmd.push_str(" -cpu cortex-a53");
    cmd.push_str(&format!(" -smp 2"));
    cmd.push_str(&format!(" -m {}", ram));
    cmd.push_str(" -accel tcg,thread=multi");
    cmd.push_str(" -nographic");
    cmd.push_str(" -serial mon:stdio");
    cmd.push_str(" -netdev user,id=net0,hostfwd=tcp::5555-:5555");
    cmd.push_str(" -device virtio-net-pci,netdev=net0");
    cmd.push_str(&format!(" -drive file={},format=raw,if=virtio,cache=none", guest_image));
    if let Some(apk) = apk_path {
        cmd.push_str(&format!(" -virtfs local,path={},mount_tag=apk,security_model=none", apk));
    }
    cmd.push_str(" -device virtio-rng-pci");
    cmd
}

/// Minimum RAM (MB) for an Android guest to boot.
pub fn min_ram_mb() -> u32 { 512 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_contains_optimizations() {
        let c = qemu_command("/img/android.img", Some("/app.apk"), 256);
        assert!(c.contains("-m 512")); // clamped up
        assert!(c.contains("-accel tcg"));
        assert!(c.contains("-nographic"));
        assert!(c.contains("virtio"));
    }
    #[test]
    fn ram_clamped() {
        let c = qemu_command("/img/x.img", None, 4096);
        assert!(c.contains("-m 2048"));
    }
}
