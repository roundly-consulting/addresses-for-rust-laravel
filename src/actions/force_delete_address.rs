use laravel::event;

use crate::error::AddressesError;
use crate::events::AddressDeleted;
use crate::models::Address;

/// Deletes an address for good, trashed or not, and dispatches `AddressDeleted` (PHP's
/// `forceDelete()`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ForceDeleteAddress;

impl ForceDeleteAddress {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// Deletes the row of `address`.
    ///
    /// # Errors
    ///
    /// [`AddressesError::NotFound`] when the row is gone.
    pub async fn execute(&self, address: &Address) -> Result<(), AddressesError> {
        let deleted = Address::query().filter(Address::id.eq(address.id)).delete().await?;
        if deleted == 0 {
            return Err(AddressesError::NotFound(address.id));
        }
        event::dispatch(AddressDeleted {
            address: address.clone(),
        })
        .await?;
        Ok(())
    }
}
