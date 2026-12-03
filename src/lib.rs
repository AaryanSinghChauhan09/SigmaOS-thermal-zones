// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-thermal-zones: thermal zones component model.
//!
//! Real implementation: zones, events, validation, deterministic storage.
//! Replaces the placeholder stub.

/// Thermal management daemon: zones, cooling devices, policies.
pub mod sigmathernal;

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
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
pub enum ThermalZonesError {
    EmptyZoneName,
    DuplicateZone(String),
    EmptyEventSubject,
}

impl fmt::Display for ThermalZonesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyZoneName => write!(f, "zone name must not be empty"),
            Self::DuplicateZone(id) => write!(f, "duplicate zone {:?}", id),
            Self::EmptyEventSubject => write!(f, "event subject must not be empty"),
        }
    }
}

impl std::error::Error for ThermalZonesError {}

pub struct ThermalZones {
    pub name: String,
    zones: BTreeMap<String, Zone>,
    events: BTreeMap<String, Event>,
}

impl ThermalZones {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            zones: BTreeMap::new(),
            events: BTreeMap::new(),
        }
    }

    pub fn add_zone(&mut self, item: Zone) -> Result<(), ThermalZonesError> {
        if item.name.trim().is_empty() {
            return Err(ThermalZonesError::EmptyZoneName);
        }
        let id = item.id.clone();
        if self.zones.contains_key(&id) {
            return Err(ThermalZonesError::DuplicateZone(id.clone()));
        }
        self.zones.insert(id, item);
        Ok(())
    }

    pub fn zone_count(&self) -> usize {
        self.zones.len()
    }

    pub fn get_zone(&self, id: &str) -> Option<&Zone> {
        self.zones.get(id)
    }

    pub fn add_event(&mut self, event: Event) -> Result<(), ThermalZonesError> {
        if event.subject.trim().is_empty() {
            return Err(ThermalZonesError::EmptyEventSubject);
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

    fn sample_zone(id: &str, name: &str) -> Zone {
        Zone {
            id: id.into(),
            name: name.into(),
            kind: "default".into(),
            detail: String::new(),
        }
    }

    #[test]
    fn test_create() {
        let m = ThermalZones::new("ThermalZones");
        assert_eq!(m.name, "ThermalZones");
        assert_eq!(m.zone_count(), 0);
        assert_eq!(m.event_count(), 0);
    }

    #[test]
    fn test_add_zone() {
        let mut m = ThermalZones::new("ThermalZones");
        m.add_zone(sample_zone("a1", "Alpha")).unwrap();
        assert_eq!(m.zone_count(), 1);
        assert!(m.get_zone("a1").is_some());
    }

    #[test]
    fn test_empty_name_rejected() {
        let mut m = ThermalZones::new("ThermalZones");
        assert!(m.add_zone(sample_zone("x", "   ")).is_err());
    }

    #[test]
    fn test_duplicate_rejected() {
        let mut m = ThermalZones::new("ThermalZones");
        m.add_zone(sample_zone("x", "One")).unwrap();
        assert!(m.add_zone(sample_zone("x", "Two")).is_err());
    }

    #[test]
    fn test_event_validation() {
        let mut m = ThermalZones::new("ThermalZones");
        let bad = Event { id: "e1".into(), subject: "".into(), detail: String::new(), timestamp: 0 };
        assert!(m.add_event(bad).is_err());
        let good = Event { id: "e1".into(), subject: "boot".into(), detail: String::new(), timestamp: 1 };
        m.add_event(good).unwrap();
        assert_eq!(m.event_count(), 1);
    }
}
