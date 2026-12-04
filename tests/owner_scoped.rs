//! Owner-scoped writes through the book: only the owner's own addresses (PHP 2.1.0).

mod common;

use addresses_for_rust_laravel::{Address, AddressesError, HasAddresses, ModelRef, addresses};
use common::{Company, Person, sk, stored};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn owners() -> laravel::Result<(Company, Company, Person)> {
    Ok((
        create!(Company { name: "Acme" }).await?,
        create!(Company { name: "Other" }).await?,
        create!(Person { name: "Ada" }).await?,
    ))
}

#[laravel::test(app = common::create)]
async fn updates_and_deletes_the_owners_own_address(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let (company, _, _) = owners().await?;
    let address = company.add_address(sk("A")).await?;
    let book = company.address_book();
    let updated = book.update(&address, sk("Kosice").primary(true)).await?;
    assert_eq!(updated.city.as_deref(), Some("Kosice"));
    assert!(updated.is_primary);
    book.delete(&updated).await?;
    assert!(stored(address.id).await.is_trashed());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn refuses_another_owners_address_by_type_or_key_and_writes_nothing(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let (company, other_company, person) = owners().await?;
    for foreign in [
        other_company.add_address(sk("A")).await?,
        person.add_address(sk("B")).await?,
    ] {
        let book = company.address_book();
        let update = book.update(&foreign, sk("Hijacked")).await.err();
        assert!(matches!(update, Some(AddressesError::Ownership)));
        let delete = book.delete(&foreign).await.err();
        assert!(matches!(delete, Some(AddressesError::Ownership)));
        let promote = book.set_primary(&foreign).await.err();
        assert!(matches!(promote, Some(AddressesError::Ownership)));
        let row = stored(foreign.id).await;
        assert_ne!(row.city.as_deref(), Some("Hijacked"));
        assert!(!row.is_trashed() && !row.is_primary);
    }
    assert_eq!(
        AddressesError::Ownership.to_string(),
        "The given address does not belong to this model."
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn reads_the_owner_from_the_stored_row_not_a_forged_copy(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let (company, other, _) = owners().await?;
    let theirs = other.add_address(sk("A")).await?;
    let forged = Address {
        addressable_id: company.id,
        ..theirs.clone()
    };
    let api = addresses().await?;
    let owner = company.address_owner();
    assert!(matches!(
        api.update_for(&owner, &forged, sk("X")).await.err(),
        Some(AddressesError::Ownership)
    ));
    assert!(matches!(
        api.delete_for(&owner, &forged).await.err(),
        Some(AddressesError::Ownership)
    ));
    // A copy of the owner's address naming someone else is refused too.
    let mine = company.add_address(sk("B")).await?;
    let renamed = Address {
        addressable_type: "person".to_owned(),
        ..mine.clone()
    };
    assert!(matches!(
        api.update_for(&owner, &renamed, sk("X")).await.err(),
        Some(AddressesError::Ownership)
    ));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_bare_update_and_delete_stay_unscoped(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let (_, other, _) = owners().await?;
    let theirs = other.add_address(sk("A")).await?;
    let api = addresses().await?;
    api.update(&theirs, sk("Kosice")).await?;
    api.delete(&theirs).await?;
    let row = stored(theirs.id).await;
    assert_eq!(row.city.as_deref(), Some("Kosice"));
    assert!(row.is_trashed());
    assert!(matches!(
        api.delete_for(&ModelRef::new("company", "abc"), &theirs).await.err(),
        Some(AddressesError::Ownership)
    ));
    Ok(())
}
