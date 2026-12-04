//! Input and output values (the PHP DTOs).

use serde_json::Value;

use crate::config::AddressesConfig;
use crate::error::AddressesError;
use crate::types::{self, php_trim};

/// The most characters a text column (`varchar(255)`) holds.
const MAX_LENGTH: usize = 255;

/// One address to add or write over an existing one.
///
/// ```ignore
/// let data = AddressData::new("Bratislava", "Hlavná 1", "811 01", "sk")
///     .name("HQ")
///     .kind(AddressType::Billing)
///     .primary(true);
/// ```
///
/// Values are checked when the address is written: the strings are trimmed, a blank name is
/// none, the country is normalised (when `ADDRESSES_NORMALISE_COUNTRY` is on) and the type must
/// be configured. [`validated`](Self::validated) runs the same checks up front.
#[derive(Debug, Clone, PartialEq)]
pub struct AddressData {
    /// The city.
    pub city: String,
    /// The street line.
    pub street: String,
    /// The postal code.
    pub postal_code: String,
    /// The country code.
    pub country_iso: String,
    /// The display name.
    pub name: Option<String>,
    /// The type key; `None` takes `ADDRESSES_DEFAULT_TYPE`.
    pub kind: Option<String>,
    /// Whether it becomes the owner's primary address of its type.
    pub is_primary: bool,
    /// Free-form data, stored as JSON.
    pub meta: Option<Value>,
}

impl AddressData {
    /// An address of the default type, not primary.
    pub fn new(
        city: impl Into<String>,
        street: impl Into<String>,
        postal_code: impl Into<String>,
        country_iso: impl Into<String>,
    ) -> Self {
        Self {
            city: city.into(),
            street: street.into(),
            postal_code: postal_code.into(),
            country_iso: country_iso.into(),
            name: None,
            kind: None,
            is_primary: false,
            meta: None,
        }
    }

    /// Sets the display name.
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Sets the type: an [`AddressType`](crate::AddressType) or a configured key.
    #[must_use]
    pub fn kind(mut self, kind: impl AsRef<str>) -> Self {
        self.kind = Some(kind.as_ref().to_owned());
        self
    }

    /// Makes it the owner's primary address of its type, or not.
    #[must_use]
    pub fn primary(mut self, is_primary: bool) -> Self {
        self.is_primary = is_primary;
        self
    }

    /// Sets the free-form data.
    #[must_use]
    pub fn meta(mut self, meta: Value) -> Self {
        self.meta = Some(meta);
        self
    }

    /// The values as they are stored: trimmed, a blank name as none, the country normalised and
    /// the type resolved (the default type when none is set).
    ///
    /// # Errors
    ///
    /// [`AddressesError::InvalidCountry`] when normalisation is on and the code isn't two or
    /// three letters; [`AddressesError::InvalidType`] when the type (or, with none, the default
    /// type) isn't configured; [`AddressesError::TooLong`] when a text field is longer than 255
    /// characters.
    pub fn validated(&self) -> Result<Self, AddressesError> {
        let validated = self.normalised()?;
        validated.check_lengths()?;
        Ok(validated)
    }

    /// Every text field fits its `varchar(255)` column (counted in characters, as PostgreSQL and
    /// MySQL count them), so an over-long value is a 422 on every engine instead of a database
    /// error on PostgreSQL and MySQL and a silent write on SQLite.
    fn check_lengths(&self) -> Result<(), AddressesError> {
        let fields = [
            ("name", self.name.as_deref().unwrap_or_default()),
            ("city", self.city.as_str()),
            ("street", self.street.as_str()),
            ("postal_code", self.postal_code.as_str()),
            ("country_iso", self.country_iso.as_str()),
        ];
        match fields.into_iter().find(|(_, value)| value.chars().count() > MAX_LENGTH) {
            Some((field, _)) => Err(AddressesError::TooLong { field, max: MAX_LENGTH }),
            None => Ok(()),
        }
    }

    fn normalised(&self) -> Result<Self, AddressesError> {
        let config = AddressesConfig::current();
        let country_iso = if config.normalise_country {
            crate::country::normalise(&self.country_iso)?
        } else {
            php_trim(&self.country_iso).to_owned()
        };
        let kind = match &self.kind {
            Some(kind) => types::resolve_in(&config.types, kind)?,
            None => config.resolved_default_type()?,
        };
        Ok(Self {
            city: php_trim(&self.city).to_owned(),
            street: php_trim(&self.street).to_owned(),
            postal_code: php_trim(&self.postal_code).to_owned(),
            country_iso,
            name: self
                .name
                .as_deref()
                .map(php_trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
            kind: Some(kind),
            is_primary: self.is_primary,
            meta: self.meta.clone(),
        })
    }

    /// The type as stored: the set type's key, else the default type.
    ///
    /// # Errors
    ///
    /// As [`validated`](Self::validated), for the type.
    pub fn type_key(&self) -> Result<String, AddressesError> {
        match &self.kind {
            Some(kind) => types::resolve(kind),
            None => types::default_type(),
        }
    }
}

/// Which of an owner's addresses to read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddressQuery {
    /// Only this type (a key, normalised but not checked against the configured types).
    pub kind: Option<String>,
    /// Only primary addresses.
    pub primary: bool,
}

impl AddressQuery {
    /// Every live address.
    pub fn all() -> Self {
        Self::default()
    }

    /// Only primary addresses.
    #[must_use]
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    /// Only addresses of `kind`.
    #[must_use]
    pub fn of_type(mut self, kind: impl AsRef<str>) -> Self {
        self.kind = Some(types::key(kind.as_ref()));
        self
    }
}
