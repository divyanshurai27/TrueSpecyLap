//! Raw hardware facts as printed by `scripts/collect.ps1`.
//!
//! Every field is optional: a section the collector could not read arrives as `null`
//! and is reported later as "Not supported", never as a failure.

use serde::{de::DeserializeOwned, Deserialize, Deserializer};

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Facts {
    pub os: Option<Os>,
    pub system: Option<SystemInfo>,
    pub cpu: Option<Cpu>,
    #[serde(deserialize_with = "one_or_many")]
    pub ram: Vec<RamModule>,
    #[serde(deserialize_with = "one_or_many")]
    pub gpus: Vec<Gpu>,
    #[serde(deserialize_with = "one_or_many")]
    pub nvidia: Vec<NvidiaGpu>,
    #[serde(deserialize_with = "one_or_many")]
    pub disks: Vec<Disk>,
    pub battery: Option<Battery>,
    pub power: Option<Power>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Os {
    pub caption: Option<String>,
    pub build: Option<String>,
    pub install_date: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SystemInfo {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub board: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Cpu {
    pub name: Option<String>,
    pub cores: Option<u32>,
    pub threads: Option<u32>,
    // The collector writes "maxClockMHz"; camelCase would expect "maxClockMhz".
    #[serde(rename = "maxClockMHz")]
    pub max_clock_mhz: Option<u32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RamModule {
    pub manufacturer: Option<String>,
    pub part_number: Option<String>,
    pub capacity_bytes: Option<u64>,
    #[serde(rename = "ratedMTs")]
    pub rated_mts: Option<u32>,
    #[serde(rename = "runningMTs")]
    pub running_mts: Option<u32>,
    pub slot: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Gpu {
    pub name: Option<String>,
    pub driver_version: Option<String>,
    /// Win32_VideoController.AdapterRAM: a 32-bit field, wrong above 4 GB.
    pub wmi_vram_bytes: Option<u64>,
    /// HardwareInformation.qwMemorySize from the display driver's registry key.
    pub registry_vram_bytes: Option<u64>,
    pub horizontal_res: Option<u32>,
    pub vertical_res: Option<u32>,
    pub refresh_hz: Option<u32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NvidiaGpu {
    pub name: Option<String>,
    #[serde(rename = "memoryMiB")]
    pub memory_mib: Option<f64>,
    pub temperature_c: Option<f64>,
    pub driver_version: Option<String>,
    pub power_limit_w: Option<f64>,
    pub default_power_w: Option<f64>,
    pub max_power_w: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Disk {
    pub name: Option<String>,
    pub media_type: Option<String>,
    pub bus_type: Option<String>,
    pub health: Option<String>,
    pub size_bytes: Option<u64>,
    /// Holds Windows (drive C:).
    pub is_system: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Battery {
    #[serde(rename = "designMWh")]
    pub design_mwh: Option<u64>,
    #[serde(rename = "fullMWh")]
    pub full_mwh: Option<u64>,
    pub cycles: Option<u32>,
    pub chemistry: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Power {
    pub on_ac: Option<bool>,
}

/// PowerShell's ConvertTo-Json turns a one-item array into a bare object and an
/// empty result into null, so list sections accept all three shapes.
#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMany<T> {
    Many(Vec<T>),
    One(T),
}

fn one_or_many<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    Ok(match Option::<OneOrMany<T>>::deserialize(deserializer)? {
        None => Vec::new(),
        Some(OneOrMany::Many(items)) => items,
        Some(OneOrMany::One(item)) => vec![item],
    })
}
