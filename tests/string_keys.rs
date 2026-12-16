//! Owners keyed by UUID or ULID (`ADDRESSES_KEY_TYPE=uuid|ulid`), built with the `uuid-keys` /
//! `ulid-keys` feature: `cargo test --features sqlite,uuid-keys --test string_keys`.

#![cfg(any(feature = "uuid-keys", feature = "ulid-keys"))]

mod common;

use addresses_for_rust_laravel::{Address, AddressBook, AddressType, AddressesError, ModelRef, RefKey, key_type};
use common::sk;
use laravel::testing::prelude::*;

fn keyed() -> Application {
    common::configure().with_env("ADDRESSES_KEY_TYPE", key_type()).create()
}

fn key() -> String {
    if key_type() == "uuid" {
        "0193b6a2-6f1e-7c3a-9d2b-4c5e6f708192".to_owned()
    } else {
        "01HZY3M5Q8V2N4K6R9T0W1X2Y3".to_owned()
    }
}

fn owner() -> ModelRef {
    ModelRef {
        kind: "customer".into(),
        id: RefKey::String(key()),
    }
}

#[laravel::test(app = keyed)]
async fn a_string_keyed_owner_keeps_an_address_book(_app: Application) -> laravel::Result<()> {
    let book = AddressBook::new(owner());
    let address = book
        .add(sk("Bratislava").kind(AddressType::Billing).primary(true))
        .await?;
    assert!(address.is_owned_by(&owner()));
    assert_eq!(
        address.addressable().id.to_string().to_lowercase(),
        key().to_lowercase()
    );

    let all = book.all().await?;
    assert_eq!(all.iter().map(|a| a.id).collect::<Vec<_>>(), vec![address.id]);
    let primary = book.primary_of(AddressType::Billing).await?;
    assert_eq!(primary.map(|a| a.id), Some(address.id));

    let other = ModelRef {
        kind: "customer".into(),
        id: RefKey::String("not-a-key".into()),
    };
    assert!(matches!(
        AddressBook::new(other).add(sk("A")).await,
        Err(AddressesError::UnsupportedKey(_))
    ));
    let integer = ModelRef::new("customer", 5_i64);
    assert!(matches!(
        AddressBook::new(integer).all().await,
        Err(AddressesError::UnsupportedKey(_))
    ));
    Ok(())
}

#[laravel::test(app = keyed)]
async fn the_factory_writes_string_owner_keys(_app: Application) -> laravel::Result<()> {
    let address = Address::factory().for_owner(&owner()).create().await?;
    assert!(address.is_owned_by(&owner()));
    let anonymous = Address::factory().create().await?;
    assert_ne!(anonymous.addressable_id, address.addressable_id);
    Ok(())
}

#[laravel::test]
async fn the_boot_refuses_a_key_type_this_build_does_not_store() {
    let booted = common::configure()
        .with_env("ADDRESSES_KEY_TYPE", "bigint")
        .create()
        .boot()
        .await;
    assert!(booted.is_err());
    keyed().boot().await.unwrap_or_else(|error| panic!("{error}"));
}

/// Q28: a ULID owner key is stored lower case, as PHP's `HasUlids` writes it, so a row PHP wrote is
/// found however the caller spells the key.
#[cfg(feature = "ulid-keys")]
#[laravel::test(app = keyed)]
async fn ulid_owner_keys_are_stored_and_matched_lower_case(_app: Application) -> laravel::Result<()> {
    let upper = ModelRef {
        kind: "customer".into(),
        id: RefKey::String(key().to_uppercase()),
    };
    let address = AddressBook::new(upper.clone()).add(sk("Bratislava")).await?;
    let stored: Vec<String> = laravel::db::table("addresses")
        .select(["addressable_id"])
        .pluck("addressable_id")
        .await?;
    assert_eq!(stored, vec![key().to_lowercase()]);
    assert_eq!(address.addressable().id.to_string(), key().to_lowercase());

    let lower = ModelRef {
        kind: "customer".into(),
        id: RefKey::String(key().to_lowercase()),
    };
    assert_eq!(AddressBook::new(lower).all().await?.len(), 1);
    assert_eq!(AddressBook::new(upper).all().await?.len(), 1);
    Ok(())
}
