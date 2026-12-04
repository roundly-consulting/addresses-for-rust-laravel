use laravel::event;
use laravel::model::update;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use super::group;
use crate::error::AddressesError;
use crate::events::AddressDeleted;
use crate::models::Address;

/// Trashes an address (sets `deleted_at`) and dispatches `AddressDeleted`. A trashed primary
/// keeps its flag, so a restore can undo the delete.
///
/// Given an owner, the address must be theirs: the stored row is read under a lock and
/// compared by morph name and key, so neither a forged copy nor a row moved to another owner
/// meanwhile gets through. Without one, any address is trashed.
#[derive(Debug, Clone, Copy, Default)]
pub struct DeleteAddress;

impl DeleteAddress {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Trashes `address`.
    ///
    /// # Errors
    ///
    /// [`AddressesError::Ownership`] when `owner` is given and the address isn't theirs,
    /// [`AddressesError::NotFound`] when the row is gone.
    pub async fn execute(&self, address: &Address, owner: Option<&ModelRef>) -> Result<(), AddressesError> {
        let id = address.id;
        let trashed = group::transaction(async || {
            let mut stored = group::read(id, true).await?.ok_or(AddressesError::NotFound(id))?;
            if let Some(owner) = owner
                && (!address.is_owned_by(owner) || !stored.is_owned_by(owner))
            {
                return Err(AddressesError::Ownership);
            }
            update!(stored {
                deleted_at: Some(laravel::now())
            })
            .await?;
            Ok(stored)
        })
        .await?;
        event::dispatch(AddressDeleted { address: trashed }).await?;
        Ok(())
    }
}
