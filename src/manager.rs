//! The contract's implementation: thin methods that run an action each.

use package_toolkit_for_rust_laravel::async_trait;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use crate::actions::{
    CreateAddress, DeleteAddress, ForceDeleteAddress, ListAddresses, ResolveCountryName, RestoreAddress,
    SetPrimaryAddress, UpdateAddress,
};
use crate::contract::AddressesApi;
use crate::data::{AddressData, AddressQuery};
use crate::error::AddressesError;
use crate::models::Address;

/// The package's API, for dependency injection; [`addresses()`](crate::addresses) resolves it
/// (or the fake a test swapped in).
#[derive(Debug, Clone, Copy, Default)]
pub struct AddressManager;

#[async_trait]
impl AddressesApi for AddressManager {
    async fn add(&self, owner: &ModelRef, data: AddressData) -> Result<Address, AddressesError> {
        Box::pin(CreateAddress::new().execute(owner, data)).await
    }

    async fn update(&self, address: &Address, data: AddressData) -> Result<Address, AddressesError> {
        Box::pin(UpdateAddress::new().execute(address, data, None)).await
    }

    async fn update_for(
        &self,
        owner: &ModelRef,
        address: &Address,
        data: AddressData,
    ) -> Result<Address, AddressesError> {
        Box::pin(UpdateAddress::new().execute(address, data, Some(owner))).await
    }

    async fn delete(&self, address: &Address) -> Result<(), AddressesError> {
        DeleteAddress::new().execute(address, None).await
    }

    async fn delete_for(&self, owner: &ModelRef, address: &Address) -> Result<(), AddressesError> {
        DeleteAddress::new().execute(address, Some(owner)).await
    }

    async fn set_primary(&self, owner: &ModelRef, address: &Address) -> Result<Address, AddressesError> {
        SetPrimaryAddress::new().execute(owner, address).await
    }

    async fn restore(&self, address: &Address) -> Result<bool, AddressesError> {
        RestoreAddress::new().execute(address).await
    }

    async fn force_delete(&self, address: &Address) -> Result<(), AddressesError> {
        ForceDeleteAddress::new().execute(address).await
    }

    async fn primary(&self, owner: &ModelRef, kind: Option<&str>) -> Result<Option<Address>, AddressesError> {
        let query = kind.map_or_else(AddressQuery::all, |kind| AddressQuery::all().of_type(kind));
        let addresses = ListAddresses::new().execute(owner, &query.primary()).await?;
        Ok(addresses.into_iter().next())
    }

    async fn of_type(&self, owner: &ModelRef, kind: &str) -> Result<Vec<Address>, AddressesError> {
        ListAddresses::new()
            .execute(owner, &AddressQuery::all().of_type(kind))
            .await
    }

    async fn all(&self, owner: &ModelRef) -> Result<Vec<Address>, AddressesError> {
        ListAddresses::new().execute(owner, &AddressQuery::all()).await
    }

    async fn country_name(&self, iso: &str) -> String {
        ResolveCountryName::new().execute(iso).await
    }
}
