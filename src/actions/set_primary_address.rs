use laravel::event;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use super::group;
use super::promote_address::PromoteAddress;
use crate::error::AddressesError;
use crate::events::PrimaryAddressChanged;
use crate::models::Address;

/// Promotes one of an owner's addresses to primary within its type group, demoting the
/// siblings. An address of another owner is refused (the owner scope is the security
/// boundary), and so is a trashed one, which could never be read back as the primary.
#[derive(Debug, Clone, Copy, Default)]
pub struct SetPrimaryAddress {
    promote: PromoteAddress,
}

impl SetPrimaryAddress {
    /// The action.
    pub fn new() -> Self {
        Self::default()
    }

    /// Promotes `address` and returns it as stored; dispatches `PrimaryAddressChanged` when it
    /// wasn't the primary yet.
    ///
    /// # Errors
    ///
    /// [`AddressesError::Ownership`], [`AddressesError::Trashed`], [`AddressesError::NotFound`].
    pub async fn execute(&self, owner: &ModelRef, address: &Address) -> Result<Address, AddressesError> {
        if !address.is_owned_by(owner) {
            return Err(AddressesError::Ownership);
        }
        let promoted = self.promote.execute(address.id, Some(owner)).await?;
        let stored = group::read(address.id, false)
            .await?
            .ok_or(AddressesError::NotFound(address.id))?;
        if promoted {
            event::dispatch(PrimaryAddressChanged {
                address: stored.clone(),
            })
            .await?;
        }
        Ok(stored)
    }
}
