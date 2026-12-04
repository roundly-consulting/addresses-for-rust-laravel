//! The host-model trait.

use laravel::model::Model;
use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};

use crate::book::{AddressBook, PendingAddress};
use crate::data::AddressData;
use crate::error::AddressesError;
use crate::models::Address;

/// Gives a host model an address book (PHP `HasAddresses`). Every method goes through
/// [`addresses()`](crate::addresses), so a test's fake sees each call.
///
/// ```ignore
/// impl HasAddresses for Company {}
///
/// company.add_address(AddressData::new("Bratislava", "Hlavná 1", "811 01", "SK")).await?;
/// let billing = company.primary_address_of(AddressType::Billing).await?;
/// ```
pub trait HasAddresses: Model + Send + Sync
where
    Self::Key: Into<RefKey>,
{
    /// This model as an address owner: its morph name and key.
    fn address_owner(&self) -> ModelRef {
        ModelRef::of(self)
    }

    /// This model's address book.
    fn address_book(&self) -> AddressBook {
        AddressBook::new(self.address_owner())
    }

    /// Adds an address.
    fn add_address(&self, data: AddressData) -> impl Future<Output = Result<Address, AddressesError>> + Send {
        let book = self.address_book();
        async move { book.add(data).await }
    }

    /// Starts a fluent address; `save()` adds it.
    fn new_address(&self) -> PendingAddress {
        self.address_book().new_address()
    }

    /// Every live address, oldest first (PHP's `addresses` relation).
    fn all_addresses(&self) -> impl Future<Output = Result<Vec<Address>, AddressesError>> + Send {
        let book = self.address_book();
        async move { book.all().await }
    }

    /// The first primary address, of any type.
    fn primary_address(&self) -> impl Future<Output = Result<Option<Address>, AddressesError>> + Send {
        let book = self.address_book();
        async move { book.primary().await }
    }

    /// The primary address of `kind`.
    fn primary_address_of(
        &self,
        kind: impl AsRef<str>,
    ) -> impl Future<Output = Result<Option<Address>, AddressesError>> + Send {
        let book = self.address_book();
        let kind = kind.as_ref().to_owned();
        async move { book.primary_of(kind).await }
    }

    /// The first address of `kind`, or its primary one with `only_primary`.
    fn address_of_type(
        &self,
        kind: impl AsRef<str>,
        only_primary: bool,
    ) -> impl Future<Output = Result<Option<Address>, AddressesError>> + Send {
        let book = self.address_book();
        let kind = kind.as_ref().to_owned();
        async move {
            if only_primary {
                book.primary_of(kind).await
            } else {
                Ok(book.of_type(kind).await?.into_iter().next())
            }
        }
    }

    /// The addresses of `kind`, oldest first.
    fn addresses_of_type(
        &self,
        kind: impl AsRef<str>,
    ) -> impl Future<Output = Result<Vec<Address>, AddressesError>> + Send {
        let book = self.address_book();
        let kind = kind.as_ref().to_owned();
        async move { book.of_type(kind).await }
    }

    /// Whether it has any live address.
    fn has_addresses(&self) -> impl Future<Output = Result<bool, AddressesError>> + Send {
        let book = self.address_book();
        async move { Ok(!book.all().await?.is_empty()) }
    }

    /// Promotes one of its addresses to primary within its type group.
    fn set_primary_address(&self, address: &Address) -> impl Future<Output = Result<Address, AddressesError>> + Send {
        let book = self.address_book();
        let address = address.clone();
        async move { book.set_primary(&address).await }
    }
}
