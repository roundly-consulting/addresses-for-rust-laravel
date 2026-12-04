//! The fake: records every call, writes nothing, and answers reads like the real manager would.

mod common;

use addresses_for_rust_laravel::{Address, AddressType, AddressesError, HasAddresses, addresses};
use common::{Company, Person, sk, stored};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn company() -> laravel::Result<Company> {
    create!(Company { name: "Acme" }).await
}

#[laravel::test(app = common::create)]
async fn records_adds_from_the_book_the_builder_and_the_trait_without_writing(app: Application) -> laravel::Result<()> {
    let company = company().await?;
    let fake = common::faked(&app);
    fake.assert_nothing_added();
    let added = company.add_address(sk("A").kind(AddressType::Billing)).await?;
    company
        .new_address()
        .city("B")
        .street("S")
        .postal_code("P")
        .country("sk")
        .save()
        .await?;
    company.address_book().add(sk("C")).await?;

    assert!(added.id < 0, "an address added through the fake carries a negative id");
    assert_eq!(Address::query().count().await?, 0);
    let owner = company.address_owner();
    fake.assert_added(Some(&owner));
    fake.assert_added_where(Some(&owner), |data| data.kind.as_deref() == Some("billing"));
    fake.assert_added_where(None, |data| data.country_iso == "SK");
    assert_eq!(fake.added().len(), 3);
    // Invalid data is refused like the real manager refuses it.
    assert!(matches!(
        company.add_address(sk("D").kind("postal")).await.err(),
        Some(AddressesError::InvalidType(_))
    ));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn answers_reads_from_stored_rows_plus_what_was_added(app: Application) -> laravel::Result<()> {
    let company = company().await?;
    let person = create!(Person { name: "Ada" }).await?;
    let stored_primary = company.add_address(sk("A").primary(true)).await?;
    let _fake = common::faked(&app);
    let added = company.add_address(sk("B").primary(true)).await?;
    person.add_address(sk("C")).await?;

    let all: Vec<i64> = company.all_addresses().await?.iter().map(|a| a.id).collect();
    assert_eq!(all, vec![stored_primary.id, added.id]);
    // The added primary took the group over, as the real promotion would.
    assert_eq!(company.primary_address().await?.map(|a| a.id), Some(added.id));
    assert_eq!(company.addresses_of_type("default").await?.len(), 2);
    assert_eq!(
        person.all_addresses().await?.len(),
        1,
        "added addresses are scoped to their owner"
    );
    assert!(stored(stored_primary.id).await.is_primary, "nothing was written");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn records_updates_deletes_and_promotions_and_reflects_them(app: Application) -> laravel::Result<()> {
    let company = company().await?;
    let first = company.add_address(sk("A").primary(true)).await?;
    let second = company.add_address(sk("B")).await?;
    let fake = common::faked(&app);
    let api = addresses().await?;
    fake.assert_nothing_updated();
    fake.assert_nothing_deleted();
    fake.assert_nothing_primary_set();

    let promoted = company.set_primary_address(&second).await?;
    assert!(promoted.is_primary);
    fake.assert_primary_set(Some(&second));
    assert_eq!(company.primary_address().await?.map(|a| a.id), Some(second.id));

    let updated = api.update(&first, sk("Kosice").kind(AddressType::Home)).await?;
    assert_eq!(updated.city.as_deref(), Some("Kosice"));
    fake.assert_updated(Some(&first));
    fake.assert_updated_where(None, |data| data.city == "Kosice");
    let homes = company.addresses_of_type(AddressType::Home).await?;
    assert_eq!(homes.len(), 1);

    api.delete(&second).await?;
    fake.assert_deleted(Some(&second));
    assert!(company.primary_address().await?.is_none());
    assert_eq!(company.all_addresses().await?.len(), 1);

    // A deleted address can't become primary, through the fake either.
    assert!(matches!(
        company.set_primary_address(&second).await.err(),
        Some(AddressesError::Trashed)
    ));
    assert!(matches!(
        api.update(&second, sk("B").primary(true)).await.err(),
        Some(AddressesError::Trashed)
    ));
    // Nothing was written.
    assert_eq!(stored(first.id).await.city.as_deref(), Some("A"));
    assert!(!stored(second.id).await.is_trashed());

    api.restore(&second).await?;
    fake.assert_restored(Some(&second));
    assert_eq!(company.all_addresses().await?.len(), 2);
    api.force_delete(&second).await?;
    assert_eq!(company.all_addresses().await?.len(), 1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn applies_updates_to_addresses_added_through_the_fake(app: Application) -> laravel::Result<()> {
    let company = company().await?;
    let fake = common::faked(&app);
    let added = company.add_address(sk("A")).await?;
    let book = company.address_book();
    let updated = book.update(&added, sk("Kosice").primary(true)).await?;
    assert_eq!(updated.id, added.id);
    let all = company.all_addresses().await?;
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].city.as_deref(), Some("Kosice"));
    assert!(all[0].is_primary);
    book.set_primary(&added).await?;
    book.delete(&added).await?;
    assert!(company.all_addresses().await?.is_empty());
    fake.assert_deleted(None);
    fake.assert_primary_set(None);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn enforces_ownership_against_the_stored_row(app: Application) -> laravel::Result<()> {
    let company = company().await?;
    let person = create!(Person { name: "Ada" }).await?;
    let theirs = person.add_address(sk("A")).await?;
    let fake = common::faked(&app);
    let book = company.address_book();
    assert!(matches!(
        book.update(&theirs, sk("X")).await.err(),
        Some(AddressesError::Ownership)
    ));
    assert!(matches!(
        book.delete(&theirs).await.err(),
        Some(AddressesError::Ownership)
    ));
    assert!(matches!(
        book.set_primary(&theirs).await.err(),
        Some(AddressesError::Ownership)
    ));
    // A forged copy claiming the company is checked against the stored row.
    let forged = Address {
        addressable_type: "company".to_owned(),
        addressable_id: company.id,
        ..theirs.clone()
    };
    assert!(matches!(
        book.update(&forged, sk("X")).await.err(),
        Some(AddressesError::Ownership)
    ));
    fake.assert_nothing_updated();
    fake.assert_nothing_deleted();
    fake.assert_nothing_primary_set();
    Ok(())
}

#[laravel::test(app = common::create)]
async fn promotes_in_the_type_its_own_update_gave_the_address(app: Application) -> laravel::Result<()> {
    let company = company().await?;
    let address = company.add_address(sk("A")).await?;
    let _fake = common::faked(&app);
    let api = addresses().await?;
    api.update(&address, sk("A").kind(AddressType::Billing)).await?;
    company.set_primary_address(&address).await?;
    assert_eq!(
        company.primary_address_of(AddressType::Billing).await?.map(|a| a.id),
        Some(address.id)
    );
    assert!(company.primary_address_of("default").await?.is_none());
    assert_eq!(api.country_name("sk").await, "SK");
    assert_eq!(api.types().len(), 6);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_positive_assertion_fails_on_an_empty_fake(app: Application) -> laravel::Result<()> {
    let company = company().await?;
    let address = company.add_address(sk("A")).await?;
    let fake = common::faked(&app);
    for check in [
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fake.assert_added(None))),
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fake.assert_updated(None))),
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fake.assert_deleted(Some(&address)))),
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fake.assert_primary_set(None))),
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fake.assert_restored(None))),
    ] {
        assert!(check.is_err());
    }
    company.add_address(sk("B")).await?;
    let negative = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fake.assert_nothing_added()));
    assert!(negative.is_err());
    Ok(())
}
