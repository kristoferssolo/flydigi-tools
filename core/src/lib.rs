//! Core library for Flydigi controller support on Linux.
//!
//! Provides device discovery and HID transport abstractions.

pub mod error;

pub use error::CoreError;
use hidapi::{DeviceInfo as HidApiDeviceInfo, HidApi, HidDevice};
use std::{
    ffi::CString,
    path::{Path, PathBuf},
};
use tracing::{debug, info, trace};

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

/// A handle to an open HID device.
#[derive(Debug)]
pub struct HidDeviceHandle {
    device: HidDevice,
    path: PathBuf,
}

impl HidDeviceHandle {
    /// Get the device path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Read an input report from the device.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::IoError`] on read failure.
    pub fn read(&self, buf: &mut [u8]) -> Result<usize, CoreError> {
        let n = self
            .device
            .read(buf)
            .map_err(|source| CoreError::IoError { source })?;
        trace!(path = %self.path.display(), bytes = n, "Read input report");
        Ok(n)
    }

    /// Send a feature report to the device.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::IoError`] on write failure.
    pub fn send_feature_report(&self, data: &[u8]) -> Result<(), CoreError> {
        self.device
            .send_feature_report(data)
            .map_err(|source| CoreError::IoError { source })?;
        trace!(path = %self.path.display(), len = data.len(), "Sent feature report");
        Ok(())
    }

    /// Get a feature report from the device.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::IoError`] on read failure.
    pub fn get_feature_report(&self, data: &mut [u8], report_id: u8) -> Result<usize, CoreError> {
        data[0] = report_id;
        let n = self
            .device
            .get_feature_report(data)
            .map_err(|source| CoreError::IoError { source })?;
        trace!(path = %self.path.display(), report_id, bytes = n, "Got feature report");
        Ok(n)
    }
}

impl Drop for HidDeviceHandle {
    fn drop(&mut self) {
        debug!(path = %self.path.display(), "Closing HID device");
    }
}

/// Opens a HID device by its path.
///
/// # Errors
///
/// Returns [`CoreError::DeviceOpenError`] if the device cannot be opened.
///
/// # Panics
///
/// Panics if the path contains null bytes.
pub fn open_device_by_path(path: &Path) -> Result<HidDeviceHandle, CoreError> {
    info!(path = %path.display(), "Opening HID device");

    let api = HidApi::new().map_err(|source| CoreError::InitError { source })?;

    let cpath = CString::new(path.to_string_lossy().as_ref())
        .expect("device path should not contain null bytes");

    let device = api
        .open_path(&cpath)
        .map_err(|source| CoreError::DeviceOpenError {
            path: path.to_string_lossy().into_owned(),
            source,
        })?;

    Ok(HidDeviceHandle {
        device,
        path: path.to_owned(),
    })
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
    info!("Enumerating HID devices");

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

    debug!(count = devices.len(), "Found HID devices");

    Ok(devices)
}
