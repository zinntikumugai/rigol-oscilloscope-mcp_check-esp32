//! Pure logic shared by the firmware: mode parameters + validation, status/scope hints,
//! LIN framing, I2C bit-bang waveform. No ESP dependencies so it runs under `cargo test` on any host.
pub mod api;
pub mod error;
pub mod lin;
pub mod mode;
pub mod pins;
pub mod status;
pub mod wave;
pub mod wifi;

pub use error::ApiError;
pub use mode::Mode;
