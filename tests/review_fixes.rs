//! The dual-review findings, pinned: owner keys must be canonical, the fake's update + promote
//! and restore, config reads outside an application, and bounded text fields.

mod common;

use addresses_for_rust_laravel::models::scopes;
use addresses_for_rust_laravel::{
    Address, AddressBook, AddressData, AddressType, AddressesApi, AddressesError, HasAddresses, ModelRef, addresses,
    types,
};
use common::{Company, sk, stored};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test(app = common::create)]
async fn an_owner_key_written_another_way_is_refused(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let address = company.add_address(sk("A")).await?;
    assert!(address.is_owned_by(&company.address_owner()));
    assert!(address.is_owned_by(&ModelRef::new("company", company.id.to_string())));
    for spelling in [
        format!("0{}", company.id),
        format!("+{}", company.id),
        format!(" {}", company.id),
    ] {
        let other = ModelRef::new("company", spelling.clone());
        assert!(!address.is_owned_by(&other), "{spelling:?}");
        let book = AddressBook::new(other);
        assert!(
            matches!(book.add(sk("B")).await, Err(AddressesError::UnsupportedKey(_))),
            "{spelling:?}"
        );
        assert!(
            matches!(book.all().await, Err(AddressesError::UnsupportedKey(_))),
            "{spelling:?}"
        );
        assert!(book.update(&address, sk("Kosice")).await.is_err(), "{spelling:?}");
        assert!(book.delete(&address).await.is_err(), "{spelling:?}");
    }
    assert!(!stored(address.id).await.is_trashed());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_fake_refuses_an_owner_key_written_another_way(app: Application) -> laravel::Result<()> {
    let company = create!(Company { name: "Acme" }).await?;
    let _fake = common::faked(&app);
    let padded = AddressBook::new(ModelRef::new("company", format!("0{}", company.id)));
    assert!(matches!(
        padded.add(sk("A")).await,
        Err(AddressesError::UnsupportedKey(_))
    ));
    assert!(company.all_addresses().await?.is_empty());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_fake_keeps_an_update_when_the_address_is_promoted_after_it(app: Application) -> laravel::Result<()> {
    let company = create!(Company { name: "Acme" }).await?;
    let address = company.add_address(sk("Old")).await?;
    let fake = common::faked(&app);
    let owner = company.address_owner();

    fake.update(&address, sk("New")).await?;
    let promoted = fake.set_primary(&owner, &address).await?;

    assert_eq!(promoted.city.as_deref(), Some("New"));
    let all = fake.all(&owner).await?;
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].city.as_deref(), Some("New"));
    assert!(all[0].is_primary);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_fake_restores_like_the_real_action(app: Application) -> laravel::Result<()> {
    let company = create!(Company { name: "Acme" }).await?;
    let stored_primary = company.add_address(sk("Stored").primary(true)).await?;
    let fake = common::faked(&app);
    let owner = company.address_owner();

    // A live address isn't restored.
    assert!(!fake.restore(&stored_primary).await?);
    let live = fake.add(&owner, sk("Live")).await?;
    assert!(!fake.restore(&live).await?);

    // A deleted primary comes back as the primary while nothing took its slot.
    let primary = fake.add(&owner, sk("Primary").primary(true)).await?;
    fake.delete(&primary).await?;
    assert_eq!(fake.primary(&owner, None).await?.map(|a| a.id), None);
    assert!(fake.restore(&primary).await?);
    assert_eq!(fake.primary(&owner, None).await?.map(|a| a.id), Some(primary.id));
    fake.assert_restored(Some(&primary));

    // ... and plain when another address became primary meanwhile.
    fake.delete(&primary).await?;
    fake.set_primary(&owner, &live).await?;
    assert!(fake.restore(&primary).await?);
    assert_eq!(fake.primary(&owner, None).await?.map(|a| a.id), Some(live.id));
    Ok(())
}

#[test]
fn config_reads_outside_an_application_fall_back_to_the_defaults() {
    assert_eq!(types::label("head_office"), "Head Office");
    assert!(types::allows("billing"));
    assert_eq!(types::default_type().ok().as_deref(), Some("default"));
    assert_eq!(types::keys().len(), AddressType::ALL.len());
    let data = AddressData::new(" Bratislava ", "Street 1", "811 01", " sk ").validated();
    assert_eq!(data.ok().map(|data| data.country_iso), Some("SK".to_owned()));
    let _condition = scopes::in_country("sk");
}

#[test]
fn a_type_key_shape_is_checkable() {
    assert!(types::is_valid_key("head_office"));
    assert!(!types::is_valid_key("Head Office"));
}

fn too_long(error: Option<AddressesError>, field: &str) {
    match error {
        Some(error @ AddressesError::TooLong { .. }) => {
            assert!(error.to_string().contains(field), "{error}");
            assert_eq!(laravel::Error::from(error).status().as_u16(), 422);
        }
        other => panic!("expected TooLong for {field}, got {other:?}"),
    }
}

#[laravel::test(app = common::create)]
async fn text_longer_than_its_column_is_refused_before_the_write(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let long = "x".repeat(256);
    too_long(
        company.add_address(AddressData::new(&long, "S", "P", "SK")).await.err(),
        "city",
    );
    too_long(
        company.add_address(AddressData::new("C", &long, "P", "SK")).await.err(),
        "street",
    );
    too_long(
        company.add_address(AddressData::new("C", "S", &long, "SK")).await.err(),
        "postal_code",
    );
    too_long(company.add_address(sk("C").name(long.clone())).await.err(), "name");
    // Characters, not bytes: 255 two-byte letters fit a varchar(255).
    let fits = company.add_address(sk(&"č".repeat(255))).await?;
    let address = company.add_address(sk("C")).await?;
    too_long(
        addresses()
            .await?
            .update(&address, AddressData::new("C", &long, "P", "SK"))
            .await
            .err(),
        "street",
    );
    assert_eq!(Address::not_trashed().count().await?, 2);
    assert_eq!(fits.city.map(|city| city.chars().count()), Some(255));
    Ok(())
}

#[laravel::test(app = common::create_verbatim_countries)]
async fn a_verbatim_country_is_bounded_too(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    too_long(
        company
            .add_address(AddressData::new("C", "S", "P", "x".repeat(256)))
            .await
            .err(),
        "country_iso",
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn with_trashed_is_the_whole_table(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;
    let gone = company.add_address(sk("A")).await?;
    company.add_address(sk("B")).await?;
    addresses().await?.delete(&gone).await?;
    assert_eq!(Address::not_trashed().count().await?, 1);
    assert_eq!(Address::with_trashed().count().await?, 2);
    assert_eq!(Address::only_trashed().count().await?, 1);
    Ok(())
}
