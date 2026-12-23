use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SimError {
    #[error("unknown device: {0:?}")]
    UnknownDevice(crate::DeviceId),
}
