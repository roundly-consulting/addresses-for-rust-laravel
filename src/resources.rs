//! The response shape of an address (PHP `AddressResource`).

use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use serde::Serialize;
use serde_json::Value;

use crate::models::Address;

/// An address for API responses, with an explicit, stable shape. The owner isn't rendered,
/// so no model name goes over the wire.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AddressResource {
    /// The key.
    pub id: i64,
    /// The type key.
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
    /// The country's name, from the bound resolver.
    pub country_name: Option<String>,
    /// Whether it is the owner's primary address of its type.
    pub is_primary: bool,
    /// [`Address::formatted`] with `", "`.
    pub formatted: String,
    /// Free-form data.
    pub meta: Option<Value>,
    /// When it was created, as Laravel serializes dates (`2026-10-02T08:00:00.000000Z`).
    pub created_at: Option<String>,
    /// When it was last changed.
    pub updated_at: Option<String>,
}

impl AddressResource {
    /// The resource of `address` (resolving its country name).
    pub async fn new(address: &Address) -> Self {
        Self {
            id: address.id,
            kind: address.kind.clone(),
            name: address.name.clone(),
            city: address.city.clone(),
            street: address.street.clone(),
            postal_code: address.postal_code.clone(),
            country_iso: address.country_iso.clone(),
            country_name: address.country_name().await,
            is_primary: address.is_primary,
            formatted: address.formatted(", "),
            meta: address.meta.clone(),
            created_at: address.created_at.map(iso),
            updated_at: address.updated_at.map(iso),
        }
    }

    /// The resources of `addresses`, in order.
    pub async fn collection(addresses: &[Address]) -> Vec<Self> {
        let mut resources = Vec::with_capacity(addresses.len());
        for address in addresses {
            resources.push(Self::new(address).await);
        }
        resources
    }
}

/// A timestamp as Laravel's JSON serialization writes it: UTC, microseconds, `Z`.
fn iso(instant: Timestamp) -> String {
    instant
        .to_zoned_datetime(TimeZone::UTC)
        .strftime("%Y-%m-%dT%H:%M:%S%.6fZ")
        .to_string()
}
