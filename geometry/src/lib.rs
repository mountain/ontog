//! Shared constraint propagation for the geometry generator and WD1 reader.
pub mod math;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
