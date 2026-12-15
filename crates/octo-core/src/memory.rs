/// Memory budget used by OctoSpoon to stay minimal.
#[derive(Debug, Clone, Copy)]
pub struct MemoryBudget {
    pub total_bytes: u64,
    pub limit_bytes: u64,
}

impl MemoryBudget {
    /// Compute a budget from total device RAM. OctoSpoon targets <= 25% of RAM
    /// for its own working set, leaving the rest to the guest app.
    pub fn from_total_ram(total_bytes: u64) -> Self {
        Self {
            total_bytes,
            limit_bytes: total_bytes / 4,
        }
    }

    pub fn for_4gb() -> Self {
        Self::from_total_ram(4 * 1024 * 1024 * 1024)
    }

    pub fn fits(&self, need: u64) -> bool {
        need <= self.limit_bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_gb_budget() {
        let b = MemoryBudget::for_4gb();
        assert_eq!(b.limit_bytes, 1024 * 1024 * 1024);
    }
}
