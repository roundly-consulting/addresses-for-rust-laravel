use package_toolkit_for_rust_laravel::reference::ModelRef;

use super::group;
use crate::data::AddressQuery;
use crate::error::AddressesError;
use crate::models::Address;

/// Reads an owner's live addresses, oldest first. Types aren't checked against the configured
/// ones, so rows of a type since removed stay reachable.
#[derive(Debug, Clone, Copy, Default)]
pub struct ListAddresses;

impl ListAddresses {
    /// The action.
    pub fn new() -> Self {
        Self
    }

    /// `owner`'s addresses matching `query`.
    ///
    /// # Errors
    ///
    /// When the owner's key isn't an integer, or the query fails.
    pub async fn execute(&self, owner: &ModelRef, query: &AddressQuery) -> Result<Vec<Address>, AddressesError> {
        let mut builder = Address::not_trashed()
            .filter(Address::addressable_type.eq(owner.kind.as_str()))
            .filter(Address::addressable_id.eq(group::owner_id(owner)?));
        if query.primary {
            builder = builder.filter(Address::is_primary.eq(true));
        }
        if let Some(kind) = &query.kind {
            builder = builder.filter(Address::kind.eq(crate::types::key(kind)));
        }
        Ok(builder.order_by(Address::id).get().await?)
    }
}
