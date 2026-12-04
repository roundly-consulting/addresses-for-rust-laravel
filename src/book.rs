//! One owner's address book and its fluent builder.

use laravel::model::Model;
use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};
use serde_json::Value;

use crate::data::AddressData;
use crate::error::AddressesError;
use crate::models::Address;

/// One owner's addresses (PHP `Addresses::for($owner)`). Every method goes through
/// [`addresses()`](crate::addresses), so a test's fake sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressBook {
    owner: ModelRef,
}

/// The address book of a host model.
pub fn addresses_of<M>(model: &M) -> AddressBook
where
    M: Model,
    M::Key: Into<RefKey>,
{
    AddressBook::new(ModelRef::of(model))
}

impl AddressBook {
    /// The book of `owner`.
    pub fn new(owner: ModelRef) -> Self {
        Self { owner }
    }

    /// The owner.
    pub fn owner(&self) -> &ModelRef {
        &self.owner
    }

    /// Starts a fluent address for this owner; [`PendingAddress::save`] adds it.
    pub fn new_address(&self) -> PendingAddress {
        PendingAddress::new(self.clone())
    }

    /// Adds an address.
    ///
    /// # Errors
    ///
    /// As [`AddressesApi::add`](crate::AddressesApi::add).
    pub async fn add(&self, data: AddressData) -> Result<Address, AddressesError> {
        crate::addresses().await?.add(&self.owner, data).await
    }

    /// The first primary address, of any type.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn primary(&self) -> Result<Option<Address>, AddressesError> {
        crate::addresses().await?.primary(&self.owner, None).await
    }

    /// The primary address of `kind`.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn primary_of(&self, kind: impl AsRef<str>) -> Result<Option<Address>, AddressesError> {
        crate::addresses()
            .await?
            .primary(&self.owner, Some(kind.as_ref()))
            .await
    }

    /// The addresses of `kind`, oldest first. Types aren't checked against the configured ones,
    /// so rows of a type since removed stay reachable.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn of_type(&self, kind: impl AsRef<str>) -> Result<Vec<Address>, AddressesError> {
        crate::addresses().await?.of_type(&self.owner, kind.as_ref()).await
    }

    /// Every address, oldest first.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn all(&self) -> Result<Vec<Address>, AddressesError> {
        crate::addresses().await?.all(&self.owner).await
    }

    /// Writes `data` over one of this owner's addresses, after checking against the stored row
    /// that it is theirs.
    ///
    /// # Errors
    ///
    /// [`AddressesError::Ownership`] when it belongs to another owner, and as
    /// [`AddressesApi::update`](crate::AddressesApi::update).
    pub async fn update(&self, address: &Address, data: AddressData) -> Result<Address, AddressesError> {
        crate::addresses().await?.update_for(&self.owner, address, data).await
    }

    /// Trashes one of this owner's addresses, after checking against the stored row that it is
    /// theirs.
    ///
    /// # Errors
    ///
    /// [`AddressesError::Ownership`] when it belongs to another owner.
    pub async fn delete(&self, address: &Address) -> Result<(), AddressesError> {
        crate::addresses().await?.delete_for(&self.owner, address).await
    }

    /// Promotes one of this owner's addresses to primary within its type group.
    ///
    /// # Errors
    ///
    /// [`AddressesError::Ownership`] when it belongs to another owner,
    /// [`AddressesError::Trashed`] when it is trashed.
    pub async fn set_primary(&self, address: &Address) -> Result<Address, AddressesError> {
        crate::addresses().await?.set_primary(&self.owner, address).await
    }
}

/// A fluent address for one owner (PHP `PendingAddress`), built with
/// [`AddressBook::new_address`] or [`HasAddresses::new_address`](crate::HasAddresses::new_address).
#[derive(Debug, Clone, PartialEq)]
pub struct PendingAddress {
    book: AddressBook,
    city: Option<String>,
    street: Option<String>,
    postal_code: Option<String>,
    country: Option<String>,
    name: Option<String>,
    kind: Option<String>,
    is_primary: bool,
    meta: Option<Value>,
}

impl PendingAddress {
    fn new(book: AddressBook) -> Self {
        Self {
            book,
            city: None,
            street: None,
            postal_code: None,
            country: None,
            name: None,
            kind: None,
            is_primary: false,
            meta: None,
        }
    }

    /// The type: an [`AddressType`](crate::AddressType) or a configured key. Without one the
    /// address gets `ADDRESSES_DEFAULT_TYPE`.
    #[must_use]
    pub fn kind(mut self, kind: impl AsRef<str>) -> Self {
        self.kind = Some(kind.as_ref().to_owned());
        self
    }

    /// The display name.
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Makes it the primary address of its type, or not.
    #[must_use]
    pub fn primary(mut self, is_primary: bool) -> Self {
        self.is_primary = is_primary;
        self
    }

    /// The city (PHP `in()`).
    #[must_use]
    pub fn city(mut self, city: impl Into<String>) -> Self {
        self.city = Some(city.into());
        self
    }

    /// The street line (PHP `at()`).
    #[must_use]
    pub fn street(mut self, street: impl Into<String>) -> Self {
        self.street = Some(street.into());
        self
    }

    /// The postal code.
    #[must_use]
    pub fn postal_code(mut self, postal_code: impl Into<String>) -> Self {
        self.postal_code = Some(postal_code.into());
        self
    }

    /// The country code.
    #[must_use]
    pub fn country(mut self, country: impl Into<String>) -> Self {
        self.country = Some(country.into());
        self
    }

    /// Free-form data.
    #[must_use]
    pub fn meta(mut self, meta: Value) -> Self {
        self.meta = Some(meta);
        self
    }

    /// The address data: every required field must be set and not blank.
    ///
    /// # Errors
    ///
    /// [`AddressesError::Incomplete`] naming the missing fields.
    pub fn data(&self) -> Result<AddressData, AddressesError> {
        let missing: Vec<&'static str> = [
            ("city", &self.city),
            ("street", &self.street),
            ("postal_code", &self.postal_code),
            ("country", &self.country),
        ]
        .into_iter()
        .filter(|(_, value)| {
            value
                .as_deref()
                .is_none_or(|value| crate::types::php_trim(value).is_empty())
        })
        .map(|(field, _)| field)
        .collect();
        if !missing.is_empty() {
            return Err(AddressesError::Incomplete(missing));
        }
        Ok(AddressData {
            city: self.city.clone().unwrap_or_default(),
            street: self.street.clone().unwrap_or_default(),
            postal_code: self.postal_code.clone().unwrap_or_default(),
            country_iso: self.country.clone().unwrap_or_default(),
            name: self.name.clone(),
            kind: self.kind.clone(),
            is_primary: self.is_primary,
            meta: self.meta.clone(),
        })
    }

    /// Adds the address through the owner's book.
    ///
    /// # Errors
    ///
    /// [`AddressesError::Incomplete`], and as [`AddressBook::add`].
    pub async fn save(self) -> Result<Address, AddressesError> {
        let data = self.data()?;
        self.book.add(data).await
    }
}
