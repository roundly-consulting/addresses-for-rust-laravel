//! Host fixtures (`Company`, `Person`) and the test application.

#![allow(dead_code)]

use std::sync::Arc;

use addresses_for_rust_laravel::{
    Address, AddressData, AddressesApi, AddressesFake, AddressesServiceProvider, Coordinates, CountryResolver,
    HasAddresses,
};
use laravel::foundation::ApplicationBuilder;
use laravel::model::model;
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::async_trait;

laravel::db::migrations!(fn fixture_migrations = "tests/migrations");

pub const DIR: &str = env!("CARGO_MANIFEST_DIR");

#[model(morph = "company")]
pub struct Company {
    pub id: i64,
    #[default]
    pub name: String,
}

impl HasAddresses for Company {}

#[model(table = "people", morph = "person")]
pub struct Person {
    pub id: i64,
    #[default]
    pub name: String,
}

impl HasAddresses for Person {}

/// Knows Slovakia only.
pub struct StaticCountries;

#[async_trait]
impl CountryResolver for StaticCountries {
    async fn name(&self, iso: &str) -> Option<String> {
        (iso.eq_ignore_ascii_case("SK")).then(|| "Slovakia".to_owned())
    }

    async fn coordinates(&self, data: &AddressData) -> Option<Coordinates> {
        self.name(&data.country_iso).await?;
        Some(Coordinates {
            latitude: 48.1486,
            longitude: 17.1077,
        })
    }
}

pub fn configure() -> ApplicationBuilder {
    testing_for_rust_laravel::app::configure(DIR, AddressesServiceProvider)
        .with_envs([
            (
                "DB_CONNECTION",
                std::env::var("DB_CONNECTION").unwrap_or_else(|_| "sqlite".to_owned()),
            ),
            (
                "DATABASE_URL",
                std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".to_owned()),
            ),
        ])
        .with_migrations(fixture_migrations())
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}

/// Custom types: `registered` with a label, `postal`, plus `default` and `billing`.
pub fn create_with_custom_types() -> Application {
    configure()
        .with_env(
            "ADDRESSES_TYPES",
            "default,billing,registered=Registered office,postal,head_office",
        )
        .create()
}

/// Country codes stored as given.
pub fn create_verbatim_countries() -> Application {
    configure().with_env("ADDRESSES_NORMALISE_COUNTRY", "false").create()
}

/// The test application with the static country resolver bound.
pub fn create_with_countries() -> Application {
    configure()
        .with_services(|app| {
            app.instance_as(Arc::new(StaticCountries) as Arc<dyn CountryResolver>);
        })
        .create()
}

pub fn faked(app: &Application) -> Arc<AddressesFake> {
    let fake = Arc::new(AddressesFake::default());
    app.swap_as(Arc::clone(&fake) as Arc<dyn AddressesApi>);
    fake
}

pub fn sk(city: &str) -> AddressData {
    AddressData::new(city, "Street 1", "811 01", "SK")
}

/// The stored row, trashed or not.
pub async fn stored(id: i64) -> Address {
    Address::query()
        .filter(Address::id.eq(id))
        .first()
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| panic!("address {id} is gone"))
}
