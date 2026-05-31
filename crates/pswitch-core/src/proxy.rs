use std::collections::HashSet;

use crate::binding::BindingsConfig;
use crate::config::AppConfig;
use crate::error::{PswitchError, Result};

pub struct PortAllocator {
    start: u16,
    end: u16,
    used: HashSet<u16>,
}

impl PortAllocator {
    pub fn new(config: &AppConfig) -> Self {
        Self {
            start: config.daemon.port_range_start,
            end: config.daemon.port_range_end,
            used: HashSet::new(),
        }
    }

    pub fn mark_used(&mut self, port: u16) {
        self.used.insert(port);
    }

    pub fn allocate(&mut self) -> Result<u16> {
        for port in self.start..=self.end {
            if !self.used.contains(&port) {
                self.used.insert(port);
                return Ok(port);
            }
        }
        Err(PswitchError::PortUnavailable(self.start))
    }

    pub fn free(&mut self, port: u16) {
        self.used.remove(&port);
    }

    pub fn is_available(&self, port: u16) -> bool {
        port >= self.start && port <= self.end && !self.used.contains(&port)
    }

    pub fn assign_missing(&mut self, bindings: &mut BindingsConfig) -> Result<Vec<(String, u16)>> {
        // First pass: mark all already-assigned ports as used.
        for (_, binding) in bindings.all().iter() {
            if let Some(port) = binding.port {
                self.mark_used(port);
            }
        }

        // Second pass: allocate ports for unassigned bindings.
        let mut assigned = Vec::new();
        let unassigned_keys: Vec<String> = bindings
            .unassigned()
            .iter()
            .map(|(key, _)| (*key).clone())
            .collect();

        for key in unassigned_keys {
            let port = self.allocate()?;
            let path = std::path::PathBuf::from(&key);
            bindings.assign_port(&path, port)?;
            assigned.push((key, port));
        }

        Ok(assigned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_config(start: u16, end: u16) -> AppConfig {
        let mut cfg = AppConfig::default();
        cfg.daemon.port_range_start = start;
        cfg.daemon.port_range_end = end;
        cfg
    }

    #[test]
    fn sequential_allocation() {
        let config = make_config(18000, 18999);
        let mut alloc = PortAllocator::new(&config);
        assert_eq!(alloc.allocate().unwrap(), 18000);
        assert_eq!(alloc.allocate().unwrap(), 18001);
        assert_eq!(alloc.allocate().unwrap(), 18002);
    }

    #[test]
    fn reuse_freed_port() {
        let config = make_config(18000, 18002);
        let mut alloc = PortAllocator::new(&config);
        let p1 = alloc.allocate().unwrap();
        let p2 = alloc.allocate().unwrap();
        let p3 = alloc.allocate().unwrap();
        assert_eq!(p1, 18000);
        assert_eq!(p2, 18001);
        assert_eq!(p3, 18002);

        alloc.free(p2);
        assert_eq!(alloc.allocate().unwrap(), 18001);
    }

    #[test]
    fn range_exhausted() {
        let config = make_config(18000, 18001);
        let mut alloc = PortAllocator::new(&config);
        alloc.allocate().unwrap();
        alloc.allocate().unwrap();
        let result = alloc.allocate();
        assert!(result.is_err());
    }

    #[test]
    fn mark_used_skips() {
        let config = make_config(18000, 18002);
        let mut alloc = PortAllocator::new(&config);
        alloc.mark_used(18001);
        assert_eq!(alloc.allocate().unwrap(), 18000);
        assert_eq!(alloc.allocate().unwrap(), 18002); // skips 18001
    }

    #[test]
    fn is_available() {
        let config = make_config(18000, 18002);
        let mut alloc = PortAllocator::new(&config);
        assert!(alloc.is_available(18000));
        assert!(alloc.is_available(18002));
        assert!(!alloc.is_available(17999)); // below range
        assert!(!alloc.is_available(18003)); // above range

        alloc.mark_used(18001);
        assert!(!alloc.is_available(18001));

        alloc.free(18001);
        assert!(alloc.is_available(18001));
    }
}
