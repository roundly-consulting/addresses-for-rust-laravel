use laravel::event;
use laravel::model::create;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use super::group;
use super::promote_address::PromoteAddress;
use crate::data::AddressData;
use crate::error::AddressesError;
use crate::events::{AddressCreated, PrimaryAddressChanged};
use crate::models::Address;

/// Adds an address to an owner; a primary flag promotes it within its type group. The row
/// and its promotion commit together, or not at all.
#[derive(Debug, Clone, Copy, Default)]
pub struct CreateAddress {
    promote: PromoteAddress,
}

impl CreateAddress {
    /// The action.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `data` to `owner`; dispatches `AddressCreated`, then `PrimaryAddressChanged` when it
    /// became the primary.
    ///
    /// # Errors
    ///
    /// When the data is invalid ([`AddressData::validated`]), the owner's key isn't an integer,
    /// or the database fails.
    pub async fn execute(&self, owner: &ModelRef, data: AddressData) -> Result<Address, AddressesError> {
        let data = data.validated()?;
        let owner_id = group::owner_id(owner)?;
        let promote = self.promote;
        // Boxed: with a UUID/ULID owner key the future passes clippy's 16 KiB `large_futures` mark.
        let (address, promoted) = Box::pin(group::transaction(async || {
            // Inserted plain, then promoted: the promotion demotes the siblings and tells us
            // whether the address became primary.
            let address = create!(Address {
                addressable_type: owner.kind.as_str(),
                addressable_id: owner_id,
                is_primary: false,
                kind: data.kind.clone().unwrap_or_default(),
                name: data.name.clone(),
                city: Some(data.city.clone()),
                street: Some(data.street.clone()),
                postal_code: Some(data.postal_code.clone()),
                country_iso: Some(data.country_iso.clone()),
                meta: data.meta.clone(),
            })
            .await?;
            if !(data.is_primary && promote.execute(address.id, None).await?) {
                return Ok((address, false));
            }
            let address = group::read(address.id, false)
                .await?
                .ok_or(AddressesError::NotFound(address.id))?;
            Ok((address, true))
        }))
        .await?;
        event::dispatch(AddressCreated {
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
