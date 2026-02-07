use hidapi::HidError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Failed to initialize HID API: {source}")]
    InitError { source: HidError },

    #[error("No HID devices found")]
    NoDevicesFound,

    #[error("Failed to open device at path {path}: {source}")]
    DeviceOpenError { path: String, source: HidError },

    #[error("Device I/O error: {source}")]
    IoError { source: HidError },

    #[error("{message}")]
    InvalidArgument { message: String },
}
