//! The package's API: what [`addresses()`](crate::addresses) resolves.

use package_toolkit_for_rust_laravel::async_trait;
use package_toolkit_for_rust_laravel::reference::ModelRef;

use crate::data::AddressData;
use crate::error::AddressesError;
use crate::models::Address;

/// Address books of host models: add, read, write over, promote, delete and restore their
/// addresses. Owner-scoped calls take the owner as a [`ModelRef`]; the
/// [`AddressBook`](crate::AddressBook) handle and the [`HasAddresses`](crate::HasAddresses)
/// trait wrap them.
#[async_trait]
pub trait AddressesApi: Send + Sync {
    /// Adds `data` to `owner`; a primary flag promotes it within its type group.
    async fn add(&self, owner: &ModelRef, data: AddressData) -> Result<Address, AddressesError>;

    /// Writes `data` over any address; a primary flag promotes it, no flag demotes it.
    async fn update(&self, address: &Address, data: AddressData) -> Result<Address, AddressesError>;

    /// Writes `data` over one of `owner`'s addresses, checked against the stored row.
    async fn update_for(
        &self,
        owner: &ModelRef,
        address: &Address,
        data: AddressData,
    ) -> Result<Address, AddressesError>;

    /// Trashes any address (dispatches `AddressDeleted`).
    async fn delete(&self, address: &Address) -> Result<(), AddressesError>;

    /// Trashes one of `owner`'s addresses, checked against the stored row.
    async fn delete_for(&self, owner: &ModelRef, address: &Address) -> Result<(), AddressesError>;

    /// Promotes one of `owner`'s addresses to primary within its type group.
    async fn set_primary(&self, owner: &ModelRef, address: &Address) -> Result<Address, AddressesError>;

    /// Restores a trashed address; `false` when it wasn't trashed.
    async fn restore(&self, address: &Address) -> Result<bool, AddressesError>;

    /// Deletes an address for good (dispatches `AddressDeleted`).
    async fn force_delete(&self, address: &Address) -> Result<(), AddressesError>;

    /// `owner`'s first primary address, of `kind` when given.
    async fn primary(&self, owner: &ModelRef, kind: Option<&str>) -> Result<Option<Address>, AddressesError>;

    /// `owner`'s addresses of `kind`, oldest first.
    async fn of_type(&self, owner: &ModelRef, kind: &str) -> Result<Vec<Address>, AddressesError>;

    /// Every address of `owner`, oldest first.
    async fn all(&self, owner: &ModelRef) -> Result<Vec<Address>, AddressesError>;

    /// The country's name from the bound resolver, else the normalised ISO code.
    async fn country_name(&self, iso: &str) -> String;

    /// The configured type keys.
    fn types(&self) -> Vec<String> {
        crate::types::keys()
    }

    /// A type's display label: configured, translated, or a headline of the key.
    fn type_label(&self, kind: &str) -> String {
        crate::types::label(kind)
    }
}
