use laravel::event;
use laravel::model::update;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use super::group;
use super::promote_address::PromoteAddress;
use crate::data::AddressData;
use crate::error::AddressesError;
use crate::events::{AddressUpdated, PrimaryAddressChanged};
use crate::models::Address;

/// Writes an address over with new data; a primary flag promotes it within its type group, and
/// no flag demotes it. The write and the promotion commit together, or not at all.
///
/// The stored row is read under a lock and the data is written onto it, so a caller's stale
/// copy can neither skip a column nor bring a trashed row back. Given an owner, both the
/// caller's copy and the stored row must be theirs (morph name and key).
#[derive(Debug, Clone, Copy, Default)]
pub struct UpdateAddress {
    promote: PromoteAddress,
}

impl UpdateAddress {
    /// The action.
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes `data` over `address` and returns the stored row; dispatches `AddressUpdated`,
    /// then `PrimaryAddressChanged` when it became the primary.
    ///
    /// # Errors
    ///
    /// [`AddressesError::Ownership`] when `owner` is given and the address isn't theirs,
    /// [`AddressesError::NotFound`] when the row is gone, [`AddressesError::Trashed`] when a
    /// deleted address is asked to become primary, and invalid data.
    pub async fn execute(
        &self,
        address: &Address,
        data: AddressData,
        owner: Option<&ModelRef>,
    ) -> Result<Address, AddressesError> {
        let data = data.validated()?;
        let promote = self.promote;
        let id = address.id;
        // Boxed: with a UUID/ULID owner key the future passes clippy's 16 KiB `large_futures` mark.
        let promoted = Box::pin(group::transaction(async || {
            let mut stored = group::read(id, true).await?.ok_or(AddressesError::NotFound(id))?;
            if let Some(owner) = owner
                && (!address.is_owned_by(owner) || !stored.is_owned_by(owner))
            {
                return Err(AddressesError::Ownership);
            }
            let kind = data.kind.clone().unwrap_or_default();
            // Keeping the flag while the address stays in its group means a re-save of the
            // primary is no promotion; moving to another type group (or dropping the flag)
            // demotes first, so the new group never holds two.
            let is_primary = data.is_primary && stored.kind == kind && stored.is_primary;
            update!(stored {
                is_primary: is_primary,
                kind: kind,
                name: data.name.clone(),
                city: Some(data.city.clone()),
                street: Some(data.street.clone()),
                postal_code: Some(data.postal_code.clone()),
                country_iso: Some(data.country_iso.clone()),
                meta: data.meta.clone(),
            })
            .await?;
            Ok(data.is_primary && promote.execute(id, owner).await?)
        }))
        .await?;
        let address = group::read(id, false).await?.ok_or(AddressesError::NotFound(id))?;
        event::dispatch(AddressUpdated {
            address: address.clone(),
        })
        .await?;
        if promoted {
            event::dispatch(PrimaryAddressChanged {
                address: address.clone(),
            })
            .await?;
        }
        Ok(address)
    }
}
