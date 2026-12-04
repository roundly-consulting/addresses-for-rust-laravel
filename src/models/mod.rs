//! The package's model.

mod address;

pub(crate) use address::owner_key;
pub use address::{Address, AddressFactory, scopes};
