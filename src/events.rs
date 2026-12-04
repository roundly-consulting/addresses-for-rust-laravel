//! The package's events, with the PHP twin's names and payloads.
//!
//! Each waits for the surrounding transaction to commit (immediately outside one), so a write
//! that rolls back never announces itself, as the PHP events implement
//! `ShouldDispatchAfterCommit`.

use laravel::event::Event;

use crate::models::Address;

/// An address was added.
#[derive(Debug, Clone, Event)]
pub struct AddressCreated {
    /// The address.
    pub address: Address,
}

/// An address was written over.
#[derive(Debug, Clone, Event)]
pub struct AddressUpdated {
    /// The address, as stored after the write.
    pub address: Address,
}

/// An address was deleted (trashed, or deleted for good).
#[derive(Debug, Clone, Event)]
pub struct AddressDeleted {
    /// The address.
    pub address: Address,
}

/// An address became its owner's primary address of its type (by an add, an update, a
/// promotion or a restore).
#[derive(Debug, Clone, Event)]
pub struct PrimaryAddressChanged {
    /// The new primary address.
    pub address: Address,
}
