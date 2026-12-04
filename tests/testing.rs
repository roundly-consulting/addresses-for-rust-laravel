//! The host test assertions.

mod common;

use std::panic::AssertUnwindSafe;

use addresses_for_rust_laravel::testing::{assert_has_address, assert_primary_address};
use addresses_for_rust_laravel::{AddressType, HasAddresses};
use common::{Company, sk};
use futures_util::FutureExt;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test(app = common::create)]
async fn asserts_stored_and_primary_addresses(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let owner = company.address_owner();
    let missing = AssertUnwindSafe(assert_has_address(&owner, |_| true))
        .catch_unwind()
        .await;
    assert!(missing.is_err());

    let address = company
        .add_address(sk("Bratislava").kind(AddressType::Billing).primary(true))
        .await?;
    assert_has_address(&owner, |stored| stored.city.as_deref() == Some("Bratislava")).await;
    assert_primary_address(&owner, " Billing ").await;
    let not_primary = AssertUnwindSafe(assert_primary_address(&owner, AddressType::Home))
        .catch_unwind()
        .await;
    assert!(not_primary.is_err());

    company.address_book().delete(&address).await?;
    let trashed = AssertUnwindSafe(assert_primary_address(&owner, AddressType::Billing))
        .catch_unwind()
        .await;
    assert!(trashed.is_err(), "a trashed address doesn't count");
    Ok(())
}
