//! Load a complete WD1 deployment and resolve definitions in their lexical namespace.
//! The profile is embedded so the working directory never supplies implicit names.
//!
//! `Bundle::load` checks a candidate before returning it. Keep the previous bundle
//! until the new one has loaded successfully.
mod bootstrap;
mod bundle;
mod catalog;
mod laws;
mod lex;
mod library;
mod mount;
mod reading;
mod structure;
mod table;
use bootstrap::Schema;
pub use bundle::Bundle;
pub use catalog::{Catalog, Definition};
pub use mount::inspect_digests;
use ontog_geo::math;
pub use ontog_geo::math::Numbers;
pub use reading::{Output, Plan, Reader, Run};
pub use table::Table;

fn invalid(t: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, t.into())
}
