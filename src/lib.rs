// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-network-interface: network interface component model.
//!
//! Real implementation: interfaces, events, validation, deterministic storage.
//! Replaces the placeholder stub.

/// Network interface manager module.
pub mod sigmanic;

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interface {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub id: String,
    pub subject: String,
    pub detail: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkInterfaceError {
    EmptyInterfaceName,
    DuplicateInterface(String),
    EmptyEventSubject,
}

impl fmt::Display for NetworkInterfaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInterfaceName => write!(f, "interface name must not be empty"),
            Self::DuplicateInterface(id) => write!(f, "duplicate interface {:?}", id),
            Self::EmptyEventSubject => write!(f, "event subject must not be empty"),
        }
    }
}

impl std::error::Error for NetworkInterfaceError {}

pub struct NetworkInterface {
    pub name: String,
    interfaces: BTreeMap<String, Interface>,
    events: BTreeMap<String, Event>,
}

impl NetworkInterface {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            interfaces: BTreeMap::new(),
            events: BTreeMap::new(),
        }
    }

    pub fn add_interface(&mut self, item: Interface) -> Result<(), NetworkInterfaceError> {
        if item.name.trim().is_empty() {
            return Err(NetworkInterfaceError::EmptyInterfaceName);
        }
        let id = item.id.clone();
        if self.interfaces.contains_key(&id) {
            return Err(NetworkInterfaceError::DuplicateInterface(id.clone()));
        }
        self.interfaces.insert(id, item);
        Ok(())
    }

    pub fn interface_count(&self) -> usize {
        self.interfaces.len()
    }

    pub fn get_interface(&self, id: &str) -> Option<&Interface> {
        self.interfaces.get(id)
    }

    pub fn add_event(&mut self, event: Event) -> Result<(), NetworkInterfaceError> {
        if event.subject.trim().is_empty() {
            return Err(NetworkInterfaceError::EmptyEventSubject);
        }
        self.events.insert(event.id.clone(), event);
        Ok(())
    }

    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    pub fn get_event(&self, id: &str) -> Option<&Event> {
        self.events.get(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_interface(id: &str, name: &str) -> Interface {
        Interface {
            id: id.into(),
            name: name.into(),
            kind: "default".into(),
            detail: String::new(),
        }
    }

    #[test]
    fn test_create() {
        let m = NetworkInterface::new("NetworkInterface");
        assert_eq!(m.name, "NetworkInterface");
        assert_eq!(m.interface_count(), 0);
        assert_eq!(m.event_count(), 0);
    }

    #[test]
    fn test_add_interface() {
        let mut m = NetworkInterface::new("NetworkInterface");
        m.add_interface(sample_interface("a1", "Alpha")).unwrap();
        assert_eq!(m.interface_count(), 1);
        assert!(m.get_interface("a1").is_some());
    }

    #[test]
    fn test_empty_name_rejected() {
        let mut m = NetworkInterface::new("NetworkInterface");
        assert!(m.add_interface(sample_interface("x", "   ")).is_err());
    }

    #[test]
    fn test_duplicate_rejected() {
        let mut m = NetworkInterface::new("NetworkInterface");
        m.add_interface(sample_interface("x", "One")).unwrap();
        assert!(m.add_interface(sample_interface("x", "Two")).is_err());
    }

    #[test]
    fn test_event_validation() {
        let mut m = NetworkInterface::new("NetworkInterface");
        let bad = Event { id: "e1".into(), subject: "".into(), detail: String::new(), timestamp: 0 };
        assert!(m.add_event(bad).is_err());
        let good = Event { id: "e1".into(), subject: "boot".into(), detail: String::new(), timestamp: 1 };
        m.add_event(good).unwrap();
        assert_eq!(m.event_count(), 1);
    }
}
