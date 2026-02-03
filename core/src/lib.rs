use hidapi::{DeviceInfo, HidDevice};
use std::path::Path;

pub fn list_hid_devices() -> Vec<HidDevice> {
    todo!()
}

pub fn open_device<P: AsRef<Path>>(path: P) -> Result<DeviceInfo, String> {
    todo!()
}
