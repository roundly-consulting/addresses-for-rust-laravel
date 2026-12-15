//! The `addresses` row: one address of a host model.

use laravel::db::Builder;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use package_toolkit_for_rust_laravel::reference::ModelRef;
use serde_json::Value;

use crate::keys::{self, OwnerId};
use crate::types::{self, AddressType, php_trim};

/// One address of a host model (its addressable owner), by type.
///
/// Deleting an address trashes it: `deleted_at` is set and the row stays, holding no primary
/// slot. Every read of the package skips trashed rows. Laravel Rust has no global scopes, so the
/// model's generated `query()`, `find()` and `all()` can't: they read the whole table, like
/// PHP's `Address::withTrashed()`. Start your own queries from [`Address::not_trashed()`] (PHP's
/// `Address::query()`), [`Address::only_trashed()`] or, to say it out loud,
/// [`Address::with_trashed()`].
#[model(table = "addresses")]
pub struct Address {
    /// The key.
    pub id: i64,
    /// The owner's morph name.
    pub addressable_type: String,
    /// The owner's key: an integer, or a UUID / ULID with the `uuid-keys` / `ulid-keys` feature.
    pub addressable_id: OwnerId,
    /// Whether it is the owner's primary address of its type.
    #[default]
    pub is_primary: bool,
    /// The type key (the `type` column): a built-in [`AddressType`] or a configured type.
    #[default]
    #[column("type")]
    #[serde(rename = "type")]
    pub kind: String,
    /// The display name.
    pub name: Option<String>,
    /// The city.
    pub city: Option<String>,
    /// The street line.
    pub street: Option<String>,
    /// The postal code.
    pub postal_code: Option<String>,
    /// The country code.
    pub country_iso: Option<String>,
    /// Free-form data.
    pub meta: Option<Value>,
    /// When it was created.
    pub created_at: Option<Timestamp>,
    /// When it was last changed.
    pub updated_at: Option<Timestamp>,
    /// When it was trashed.
    pub deleted_at: Option<Timestamp>,
}

impl Address {
    /// Live (not trashed) addresses: PHP's default `Address::query()`.
    pub fn not_trashed() -> Builder<Self> {
        Self::query().filter(Self::deleted_at.is_null())
    }

    /// Trashed addresses only (PHP's `onlyTrashed()`).
    pub fn only_trashed() -> Builder<Self> {
        Self::query().filter(Self::deleted_at.is_not_null())
    }

    /// Every address, trashed or not (PHP's `withTrashed()`); the same as `query()`.
    pub fn with_trashed() -> Builder<Self> {
        Self::query()
    }

    /// The owner, as a morph name and key.
    pub fn addressable(&self) -> ModelRef {
        ModelRef {
            kind: self.addressable_type.clone(),
            id: keys::to_ref(&self.addressable_id),
        }
    }

    /// Whether it belongs to `owner` (morph name and key). An integer key must be written the
    /// canonical way: `"5"` names owner 5, `"05"` and `"+5"` name no owner.
    pub fn is_owned_by(&self, owner: &ModelRef) -> bool {
        self.addressable_type == owner.kind && owner_key(owner) == Some(self.addressable_id)
    }

    /// Whether it was trashed.
    pub fn is_trashed(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// The stored type key, whatever type it is.
    pub fn type_key(&self) -> &str {
        &self.kind
    }

    /// The built-in type, or `None` for a custom one.
    pub fn address_type(&self) -> Option<AddressType> {
        AddressType::from_key(&self.kind)
    }

    /// The type's display label: configured, translated, or a headline of the key.
    pub fn type_label(&self) -> String {
        types::label(&self.kind)
    }

    /// A single-line label from the populated lines, skipping empty ones:
    /// `name, street, postal_code city, country_iso`.
    pub fn formatted(&self, separator: &str) -> String {
        fn present(part: Option<&String>) -> Option<&str> {
            part.map(String::as_str).filter(|part| !php_trim(part).is_empty())
        }
        let postal_and_city = [present(self.postal_code.as_ref()), present(self.city.as_ref())]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        let postal_and_city = php_trim(&postal_and_city).to_owned();
        let postal_and_city = (!postal_and_city.is_empty()).then_some(postal_and_city);
        [
            present(self.name.as_ref()).map(str::to_owned),
            present(self.street.as_ref()).map(str::to_owned),
            postal_and_city,
            present(self.country_iso.as_ref()).map(str::to_owned),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(separator)
    }

    /// The country's name from the bound [`CountryResolver`](crate::CountryResolver), or `None`
    /// without a code, a resolver or a match.
    pub async fn country_name(&self) -> Option<String> {
        let iso = self.country_iso.as_deref()?;
        crate::country::resolver().await?.name(iso).await
    }
}

/// The owner's key as the `addressable_id` column stores it, or `None` when it isn't one (a
/// non-canonical integer such as `"05"`, or the wrong key type for this build).
pub(crate) fn owner_key(owner: &ModelRef) -> Option<OwnerId> {
    keys::parse(&owner.id)
}

/// Builds address rows: plain, of the default type, owned by `addressable` #1 unless a state
/// says otherwise.
#[factory(Address)]
pub struct AddressFactory;

impl AddressFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Address> {
        // `default`, as always — unless the configured types leave it out.
        let kind = if types::allows(AddressType::Default.as_str()) {
            AddressType::Default.as_str().to_owned()
        } else {
            types::default_type().unwrap_or_else(|_| AddressType::Default.as_str().to_owned())
        };
        let street = fake.street_address();
        let suffix = fake.pick(&["Home", "Office", "Work"]);
        create!(Address {
            addressable_type: "addressable",
            addressable_id: keys::placeholder(),
            // Plain by default: an owner holds one primary per type, so random flags would collide.
            is_primary: false,
            kind: kind,
            name: Some(format!("{street} - {suffix}")),
            city: Some(fake.city()),
            street: Some(street),
            postal_code: Some(fake.postal_code()),
            country_iso: Some(fake.country_code()),
        })
    }

    /// Owned by `owner`.
    ///
    /// # Panics
    ///
    /// When `owner`'s key isn't one this build stores (`"05"` or a UUID in the integer build):
    /// the address would silently belong to another owner.
    #[must_use]
    pub fn for_owner(self, owner: &ModelRef) -> Self {
        let kind = owner.kind.clone();
        let Some(id) = owner_key(owner) else {
            panic!(
                "can't key an address to [{}:{}]: this build stores {} owner keys, in canonical form",
                owner.kind,
                owner.id,
                keys::key_type()
            );
        };
        self.state(move |address, _| address.addressable_type(&kind).addressable_id(id))
    }

    /// The primary address of its type.
    #[must_use]
    pub fn primary(self) -> Self {
        self.state(|address, _| address.is_primary(true))
    }

    /// Of one type (a key, normalised).
    #[must_use]
    pub fn of_type(self, kind: impl AsRef<str>) -> Self {
        let kind = types::key(kind.as_ref());
        self.state(move |address, _| address.kind(&kind))
    }

    /// A billing address.
    #[must_use]
    pub fn billing(self) -> Self {
        self.of_type(AddressType::Billing)
    }

    /// A shipping address.
    #[must_use]
    pub fn shipping(self) -> Self {
        self.of_type(AddressType::Shipping)
    }
}

/// Query conditions for [`Address::query()`] (the PHP scopes).
pub mod scopes {
    use laravel::db::Condition;

    use super::Address;
    use crate::config::AddressesConfig;
    use crate::types::{self, php_trim};

    /// Primary addresses.
    pub fn primary() -> Condition {
        Address::is_primary.eq(true)
    }

    /// Addresses of `kind` (normalised, not checked).
    pub fn of_type(kind: impl AsRef<str>) -> Condition {
        Address::kind.eq(types::key(kind.as_ref()))
    }

    /// Addresses in a country, matched the way codes were stored: normalised codes are
    /// upper-case, so the argument is too; verbatim codes (`ADDRESSES_NORMALISE_COUNTRY` off)
    /// are compared case-insensitively. Alpha-2 and alpha-3 aren't cross-mapped.
    pub fn in_country(iso: &str) -> Condition {
        let iso = php_trim(iso).to_ascii_uppercase();
        if AddressesConfig::current().normalise_country {
            Address::country_iso.eq(iso)
        } else {
            // Qualified, as the PHP twin's `qualifyColumn`: a join with another `country_iso`
            // column would make the bare name ambiguous. Unquoted, so it reads the same on every
            // driver (MySQL takes `"..."` as a string).
            laravel::db::raw!("upper(addresses.country_iso) = {iso}").into()
        }
    }
}
