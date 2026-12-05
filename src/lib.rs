//! # Addresses for Laravel Rust
//!
//! Address books for your models: typed addresses (billing, shipping, your own types), one
//! primary per owner and type kept by the database, soft deletes with a restore that never
//! breaks the primary rule, country-code normalisation and an optional country resolver. The
//! Rust twin of `addresses-for-laravel`: same table, same rules, same response shape.
//!
//! The public API comes in three layers that run the same code:
//!
//! - [`addresses()`]: the facade stand-in, resolving the [`AddressesApi`] contract from the
//!   container (a test can swap in [`AddressesFake`]), with the [`AddressBook`] handle and the
//!   [`HasAddresses`] model trait on top;
//! - [`AddressManager`]: the contract's implementation, for dependency injection;
//! - [`actions`]: the use cases themselves.
//!
//! ```ignore
//! use addresses_for_rust_laravel::{AddressData, AddressType, AddressesServiceProvider, HasAddresses};
//!
//! providers.add(AddressesServiceProvider);
//!
//! impl HasAddresses for Company {}
//!
//! company
//!     .add_address(AddressData::new("Bratislava", "Hlavná 1", "811 01", "SK").kind(AddressType::Billing).primary(true))
//!     .await?;
//! let billing = company.primary_address_of(AddressType::Billing).await?;
//! ```

use laravel::container::Inject;

pub mod actions;
mod book;
pub mod config;
mod contract;
pub mod country;
pub mod data;
pub mod error;
pub mod events;
mod fake;
mod keys;
mod manager;
pub mod models;
mod provider;
pub mod resources;
pub mod rules;
pub mod testing;
mod traits;
pub mod types;

pub use book::{AddressBook, PendingAddress, addresses_of};
pub use config::{AddressesConfig, TypeList};
pub use contract::AddressesApi;
pub use country::{Coordinates, CountryResolver};
pub use data::{AddressData, AddressQuery};
pub use error::AddressesError;
pub use events::{AddressCreated, AddressDeleted, AddressUpdated, PrimaryAddressChanged};
pub use fake::AddressesFake;
pub use keys::{OwnerId, key_type};
pub use manager::AddressManager;
pub use models::{Address, AddressFactory};
pub use package_toolkit_for_rust_laravel::async_trait;
pub use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};
pub use provider::AddressesServiceProvider;
pub use resources::AddressResource;
pub use traits::HasAddresses;
pub use types::AddressType;

/// The translation namespace: `addresses::types.billing`.
pub const NAMESPACE: &str = "addresses";

/// The application's addresses API (the PHP `Addresses` facade): the manager, or the fake a
/// test swapped in.
///
/// # Errors
///
/// [`NoApplication`](package_toolkit_for_rust_laravel::app::NoApplication) (inside
/// [`AddressesError::Framework`]) outside a running application, or when the provider isn't
/// registered.
pub async fn addresses() -> Result<Inject<dyn AddressesApi>, AddressesError> {
    Ok(package_toolkit_for_rust_laravel::app::resolve::<dyn AddressesApi>().await?)
}
