#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-thermal-zones: real thermal zone monitoring via sysfs.
//!
//! Reads `/sys/class/thermal` — `thermal_zoneN` temperature (millideg
//! C), type, and trip-point files; `cooling_deviceN` cur/max state.
//! Sysfs root overridable via `SIGMAOS_SYSFS_ROOT` for tests.

use std::fmt;
use std::path::PathBuf;

#[derive(Debug)]
pub enum ThermalError {
    Io(std::io::Error),
}

impl fmt::Display for ThermalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "io error: {e}"),
        }
    }
}

impl std::error::Error for ThermalError {}

impl From<std::io::Error> for ThermalError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// One thermal trip point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TripPoint {
    /// e.g. "critical", "passive", "active".
    pub kind: String,
    /// Temperature in millidegrees Celsius.
    pub temp_mc: i64,
}

/// A `thermal_zoneN` device.
#[derive(Debug, Clone, PartialEq)]
pub struct ThermalZone {
    /// sysfs device name (`thermal_zone0`).
    pub name: String,
    /// Zone type (`acpitz`, `x86_pkg_temp`, ...).
    pub kind: String,
    /// Current temperature in millidegrees Celsius.
    pub temp_mc: Option<i64>,
    /// Temperature in whole degrees (rounded down), if known.
    pub temp_c: Option<i64>,
    pub trip_points: Vec<TripPoint>,
}

/// A `cooling_deviceN`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoolingDevice {
    pub name: String,
    pub cur_state: Option<u32>,
    pub max_state: Option<u32>,
}

/// sysfs thermal backend.
pub struct ThermalZones {
    root: PathBuf,
}

impl ThermalZones {
    /// `/sys/class/thermal`; `SIGMAOS_SYSFS_ROOT` overrides (tests).
    pub fn new() -> Self {
        let root = std::env::var_os("SIGMAOS_SYSFS_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/sys/class/thermal"));
        Self { root }
    }

    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn read_num(&self, path: &std::path::Path) -> Option<i64> {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
    }

    /// All thermal zones, sorted by zone number.
    pub fn zones(&self) -> Result<Vec<ThermalZone>, ThermalError> {
        let mut zones = Vec::new();
        let rd = match std::fs::read_dir(&self.root) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(zones),
            Err(e) => return Err(e.into()),
        };
        for ent in rd {
            let ent = ent?;
            let name = ent.file_name().to_string_lossy().into_owned();
            if !name.starts_with("thermal_zone") {
                continue;
            }
            let dir = ent.path();
            let kind = std::fs::read_to_string(dir.join("type"))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let temp_mc = self.read_num(&dir.join("temp"));
            let temp_c = temp_mc.map(|t| t / 1000);
            let trip_points = self.trip_points(&dir);
            zones.push(ThermalZone {
                name: name.clone(),
                kind,
                temp_mc,
                temp_c,
                trip_points,
            });
        }
        zones.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(zones)
    }

    fn trip_points(&self, zone_dir: &std::path::Path) -> Vec<TripPoint> {
        let mut out = Vec::new();
        for i in 0..16 {
            let kind_path = zone_dir.join(format!("trip_point_{i}_type"));
            let temp_path = zone_dir.join(format!("trip_point_{i}_temp"));
            if let (Ok(kind), Some(temp)) = (
                std::fs::read_to_string(&kind_path),
                self.read_num(&temp_path),
            ) {
                out.push(TripPoint {
                    kind: kind.trim().to_string(),
                    temp_mc: temp,
                });
            } else {
                break;
            }
        }
        out
    }

    /// All cooling devices.
    pub fn cooling_devices(&self) -> Result<Vec<CoolingDevice>, ThermalError> {
        let mut devs = Vec::new();
        let rd = match std::fs::read_dir(&self.root) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(devs),
            Err(e) => return Err(e.into()),
        };
        for ent in rd {
            let ent = ent?;
            let name = ent.file_name().to_string_lossy().into_owned();
            if !name.starts_with("cooling_device") {
                continue;
            }
            let dir = ent.path();
            devs.push(CoolingDevice {
                name,
                cur_state: self.read_num(&dir.join("cur_state")).map(|v| v as u32),
                max_state: self.read_num(&dir.join("max_state")).map(|v| v as u32),
            });
        }
        devs.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(devs)
    }

    /// Hottest zone by temperature (millidegrees), if any zone reports.
    pub fn hottest(&self) -> Result<Option<ThermalZone>, ThermalError> {
        Ok(self
            .zones()?
            .into_iter()
            .filter(|z| z.temp_mc.is_some())
            .max_by_key(|z| z.temp_mc.unwrap()))
    }
}

impl Default for ThermalZones {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_thermal(tag: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("sigmaos-thermal-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let z0 = root.join("thermal_zone0");
        std::fs::create_dir_all(&z0).unwrap();
        std::fs::write(z0.join("type"), "acpitz\n").unwrap();
        std::fs::write(z0.join("temp"), "27800\n").unwrap();
        std::fs::write(z0.join("trip_point_0_type"), "critical\n").unwrap();
        std::fs::write(z0.join("trip_point_0_temp"), "98000\n").unwrap();
        let z1 = root.join("thermal_zone1");
        std::fs::create_dir_all(&z1).unwrap();
        std::fs::write(z1.join("type"), "x86_pkg_temp\n").unwrap();
        std::fs::write(z1.join("temp"), "45000\n").unwrap();
        let c0 = root.join("cooling_device0");
        std::fs::create_dir_all(&c0).unwrap();
        std::fs::write(c0.join("cur_state"), "2\n").unwrap();
        std::fs::write(c0.join("max_state"), "9\n").unwrap();
        root
    }

    #[test]
    fn test_zones_parsed() {
        let root = fake_thermal("a");
        let tz = ThermalZones::with_root(&root);
        let zones = tz.zones().unwrap();
        assert_eq!(zones.len(), 2);
        let acpitz = zones.iter().find(|z| z.kind == "acpitz").unwrap();
        assert_eq!(acpitz.temp_mc, Some(27800));
        assert_eq!(acpitz.temp_c, Some(27));
        assert_eq!(acpitz.trip_points.len(), 1);
        assert_eq!(acpitz.trip_points[0].kind, "critical");
        assert_eq!(acpitz.trip_points[0].temp_mc, 98000);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_cooling_devices() {
        let root = fake_thermal("b");
        let devs = ThermalZones::with_root(&root).cooling_devices().unwrap();
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].cur_state, Some(2));
        assert_eq!(devs[0].max_state, Some(9));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_hottest() {
        let root = fake_thermal("c");
        let h = ThermalZones::with_root(&root).hottest().unwrap().unwrap();
        assert_eq!(h.kind, "x86_pkg_temp"); // 45C > 27.8C
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_missing_dir_empty() {
        let tz = ThermalZones::with_root("/nonexistent-thermal");
        assert!(tz.zones().unwrap().is_empty());
        assert!(tz.cooling_devices().unwrap().is_empty());
        assert!(tz.hottest().unwrap().is_none());
    }
}
pub mod sigmathernal;
