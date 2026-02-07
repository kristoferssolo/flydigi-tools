//! Core library for Flydigi controller support on Linux.
//!
//! Provides device discovery and HID transport abstractions.

pub mod error;

pub use error::CoreError;
use hidapi::{DeviceInfo as HidApiDeviceInfo, HidApi};
use std::path::PathBuf;
use tracing::debug;

/// Information about an available HID device.
#[derive(Debug, Clone)]
pub struct HidDeviceInfo {
    pub vendor_id: u16,
    pub product_id: u16,
    pub manufacturer_string: Option<String>,
    pub product_string: Option<String>,
    pub path: PathBuf,
}

impl From<&HidApiDeviceInfo> for HidDeviceInfo {
    fn from(info: &HidApiDeviceInfo) -> Self {
        Self {
            vendor_id: info.vendor_id(),
            product_id: info.product_id(),
            manufacturer_string: info.manufacturer_string().map(String::from),
            product_string: info.product_string().map(String::from),
            path: PathBuf::from(info.path().to_string_lossy().as_ref()),
        }
    }
}

/// Lists all available HID devices on the system.
///
/// Returns a vector of [`HidDeviceInfo`] containing vendor/product IDs,
/// manufacturer/product strings, and device paths.
///
/// # Errors
///
/// Returns [`CoreError::InitError`] if the HID API cannot be initialized.
pub fn list_hid_devices() -> Result<Vec<HidDeviceInfo>, CoreError> {
    let api = HidApi::new().map_err(|source| CoreError::InitError { source })?;

    let devices: Vec<HidDeviceInfo> = api
        .device_list()
        .map(|info| HidDeviceInfo {
            vendor_id: info.vendor_id(),
            product_id: info.product_id(),
            manufacturer_string: info.manufacturer_string().map(String::from),
            product_string: info.product_string().map(String::from),
            path: PathBuf::from(info.path().to_string_lossy().as_ref()),
        })
        .collect();

    debug!(count = devices.len(), "Enumerated HID devices");

    if devices.is_empty() {
        debug!("No HID devices found");
    }

    Ok(devices)
}
