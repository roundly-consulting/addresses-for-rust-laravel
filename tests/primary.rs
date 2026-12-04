//! One primary per owner and type: promotion, demotion, the database guard, trash and restore.

mod common;

use addresses_for_rust_laravel::{
    Address, AddressCreated, AddressData, AddressDeleted, AddressType, AddressUpdated, AddressesError, HasAddresses,
    PrimaryAddressChanged, addresses,
};
use common::{Company, Person, sk, stored};
use laravel::db::{self, Values};
use laravel::event;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn company() -> laravel::Result<Company> {
    create!(Company { name: "Acme" }).await
}

#[laravel::test(app = common::create)]
async fn adding_a_primary_demotes_the_previous_one_of_its_type_only(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let person = create!(Person { name: "Ada" }).await?;
    let first = company
        .add_address(sk("A").kind(AddressType::Billing).primary(true))
        .await?;
    let home = company
        .add_address(sk("B").kind(AddressType::Home).primary(true))
        .await?;
    let theirs = person
        .add_address(sk("C").kind(AddressType::Billing).primary(true))
        .await?;
    let events = event::fake();
    let second = company
        .add_address(sk("D").kind(AddressType::Billing).primary(true))
        .await?;

    assert!(second.is_primary);
    assert!(!stored(first.id).await.is_primary);
    assert!(stored(home.id).await.is_primary);
    assert!(stored(theirs.id).await.is_primary);
    events.assert_dispatched_where::<AddressCreated>(|event| event.address.id == second.id);
    events.assert_dispatched_where::<PrimaryAddressChanged>(|event| event.address.id == second.id);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn updating_promotes_demotes_and_moves_the_primary_between_groups(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let billing = company
        .add_address(sk("A").kind(AddressType::Billing).primary(true))
        .await?;
    let plain = company.add_address(sk("B").kind(AddressType::Billing)).await?;
    let api = addresses().await?;

    let events = event::fake();
    let promoted = api
        .update(&plain, sk("Kosice").kind(AddressType::Billing).primary(true))
        .await?;
    assert!(promoted.is_primary);
    assert_eq!(promoted.city.as_deref(), Some("Kosice"));
    assert!(!stored(billing.id).await.is_primary);
    events.assert_dispatched_where::<AddressUpdated>(|event| event.address.id == plain.id);
    events.assert_dispatched_times::<PrimaryAddressChanged>(1);

    // A re-save of the primary is no promotion.
    let events = event::fake();
    api.update(&promoted, sk("Kosice").kind(AddressType::Billing).primary(true))
        .await?;
    events.assert_dispatched::<AddressUpdated>();
    events.assert_not_dispatched::<PrimaryAddressChanged>();

    // Moving it to another type group promotes it there and leaves the old group empty.
    let events = event::fake();
    let moved = api
        .update(&promoted, sk("Kosice").kind(AddressType::Home).primary(true))
        .await?;
    assert!(moved.is_primary);
    assert!(company.primary_address_of(AddressType::Billing).await?.is_none());
    events.assert_dispatched_where::<PrimaryAddressChanged>(|event| event.address.type_key() == "home");

    // No flag demotes.
    let demoted = api.update(&moved, sk("Kosice").kind(AddressType::Home)).await?;
    assert!(!demoted.is_primary);
    assert!(company.primary_address().await?.is_none());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn set_primary_promotes_once_and_refuses_trashed_or_foreign_addresses(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let person = create!(Person { name: "Ada" }).await?;
    let first = company.add_address(sk("A").primary(true)).await?;
    let second = company.add_address(sk("B")).await?;

    let events = event::fake();
    let promoted = company.set_primary_address(&second).await?;
    assert!(promoted.is_primary);
    assert!(!stored(first.id).await.is_primary);
    events.assert_dispatched_where::<PrimaryAddressChanged>(|event| event.address.id == second.id);

    let events = event::fake();
    company.set_primary_address(&promoted).await?;
    events.assert_not_dispatched::<PrimaryAddressChanged>();

    let foreign = person.set_primary_address(&first).await.err();
    assert!(matches!(foreign, Some(AddressesError::Ownership)));

    company.address_book().delete(&first).await?;
    let trashed = company.set_primary_address(&first).await.err();
    assert!(matches!(trashed, Some(AddressesError::Trashed)));
    assert_eq!(
        trashed.map_or_else(String::new, |error| error.to_string()),
        "A deleted address cannot be made primary; restore it first."
    );
    // The group is left alone.
    assert!(stored(second.id).await.is_primary);

    let update = addresses().await?.update(&first, sk("A").primary(true)).await.err();
    assert!(matches!(update, Some(AddressesError::Trashed)));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn checks_ownership_against_the_stored_row(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let person = create!(Person { name: "Ada" }).await?;
    let theirs = person.add_address(sk("A")).await?;
    // A forged copy claims the company owns it.
    let forged = Address {
        addressable_type: "company".to_owned(),
        addressable_id: company.id,
        ..theirs.clone()
    };
    let refused = company.set_primary_address(&forged).await.err();
    assert!(matches!(refused, Some(AddressesError::Ownership)));
    assert!(!stored(theirs.id).await.is_primary);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_database_refuses_a_second_live_primary_in_a_group(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    company.add_address(sk("A").primary(true)).await?;
    let row = |is_primary: bool, deleted: bool| {
        let values = Values::new()
            .set("addressable_type", "company")
            .set("addressable_id", company.id)
            .set("type", "default")
            .set("is_primary", is_primary);
        if deleted {
            values.set("deleted_at", laravel::now())
        } else {
            values
        }
    };
    // In a savepoint: a refused insert aborts the surrounding transaction on PostgreSQL.
    let error = db::transaction(async |_tx| db::table("addresses").insert(row(true, false)).await)
        .await
        .err();
    if db::default_connection()?.driver() == db::Driver::Sqlite
        || db::default_connection()?.driver() == db::Driver::Postgres
    {
        assert!(error.as_ref().is_some_and(db::is_unique_violation), "{error:?}");
    }
    // Trashed primaries and plain addresses hold no slot.
    db::table("addresses").insert(row(true, true)).await?;
    db::table("addresses").insert(row(false, false)).await?;
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_deleted_primary_comes_back_as_the_primary_when_its_group_has_none(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let primary = company.add_address(sk("A").primary(true)).await?;
    let api = addresses().await?;
    let events = event::fake();
    api.delete(&primary).await?;
    events.assert_dispatched_where::<AddressDeleted>(|event| event.address.id == primary.id);
    assert!(stored(primary.id).await.is_primary, "a deleted primary keeps its flag");

    let events = event::fake();
    assert!(api.restore(&primary).await?);
    let restored = stored(primary.id).await;
    assert!(restored.is_primary && !restored.is_trashed());
    events.assert_dispatched_where::<PrimaryAddressChanged>(|event| event.address.id == primary.id);

    // Restoring a live address writes nothing.
    let events = event::fake();
    assert!(!api.restore(&restored).await?);
    events.assert_nothing_dispatched();
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_deleted_primary_comes_back_plain_once_another_was_promoted(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let primary = company.add_address(sk("A").primary(true)).await?;
    let other = company.add_address(sk("B")).await?;
    company.address_book().delete(&primary).await?;
    company.set_primary_address(&other).await?;
    assert!(
        !stored(primary.id).await.is_primary,
        "the promotion demoted the deleted primary"
    );

    let events = event::fake();
    assert!(addresses().await?.restore(&primary).await?);
    assert!(!stored(primary.id).await.is_primary);
    assert!(stored(other.id).await.is_primary);
    events.assert_not_dispatched::<PrimaryAddressChanged>();
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_restore_yields_to_a_primary_written_past_the_promotion(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let primary = company.add_address(sk("A").primary(true)).await?;
    company.address_book().delete(&primary).await?;
    // Accepted: the trashed primary holds no slot.
    let written = Address::factory()
        .for_owner(&company.address_owner())
        .primary()
        .create()
        .await?;

    assert!(addresses().await?.restore(&primary).await?);
    assert!(!stored(primary.id).await.is_primary);
    assert!(stored(written.id).await.is_primary);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn restoring_a_plain_address_and_deleting_for_good(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let plain = company.add_address(sk("A")).await?;
    let api = addresses().await?;
    api.delete(&plain).await?;
    let events = event::fake();
    assert!(api.restore(&plain).await?);
    events.assert_not_dispatched::<PrimaryAddressChanged>();

    let events = event::fake();
    api.force_delete(&plain).await?;
    events.assert_dispatched_where::<AddressDeleted>(|event| event.address.id == plain.id);
    assert_eq!(Address::query().count().await?, 0);
    for missing in [
        api.force_delete(&plain).await.err(),
        api.restore(&plain).await.err(),
        api.delete(&plain).await.err(),
        api.update(&plain, sk("A")).await.err(),
    ] {
        assert!(matches!(missing, Some(AddressesError::NotFound(id)) if id == plain.id));
    }
    let promoted = company.set_primary_address(&plain).await.err();
    assert!(matches!(promoted, Some(AddressesError::NotFound(_))));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn updates_write_onto_the_stored_row_not_a_stale_copy(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let stale = company.add_address(sk("A")).await?;
    let api = addresses().await?;

    // The stored row became the primary behind the stale copy; a plain update demotes it.
    company.set_primary_address(&stale).await?;
    let updated = api.update(&stale, sk("Kosice")).await?;
    assert!(!updated.is_primary);
    assert!(!stored(stale.id).await.is_primary);

    // A DTO value the stale copy already holds is still written.
    Address::query()
        .filter(Address::id.eq(stale.id))
        .update()
        .city(Some("Changed elsewhere".to_owned()))
        .await?;
    api.update(&stale, sk("A")).await?;
    assert_eq!(stored(stale.id).await.city.as_deref(), Some("A"));

    // A row trashed behind the copy stays trashed.
    api.delete(&stale).await?;
    api.update(&stale, sk("Zilina")).await?;
    let row = stored(stale.id).await;
    assert!(row.is_trashed());
    assert_eq!(row.city.as_deref(), Some("Zilina"));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_type_group_is_decided_from_the_stored_type(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let stale = company.add_address(sk("A")).await?;
    let api = addresses().await?;
    api.update(&stale, sk("A").kind(AddressType::Billing).primary(true))
        .await?;

    let events = event::fake();
    api.update(&stale, sk("A").kind(AddressType::Default).primary(true))
        .await?;
    let row = stored(stale.id).await;
    assert_eq!(row.type_key(), "default");
    assert!(row.is_primary);
    assert!(company.primary_address_of(AddressType::Billing).await?.is_none());
    events.assert_dispatched_where::<PrimaryAddressChanged>(|event| event.address.id == stale.id);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn events_wait_for_the_host_transaction(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = company().await?;
    let stored_address = company.add_address(sk("Zilina")).await?;
    let events = event::fake();

    let rolled_back: laravel::Result<()> = db::transaction(async |_tx| {
        run_every_event(&company, &stored_address).await?;
        Err(laravel::Error::msg("host rollback"))
    })
    .await;
    assert!(rolled_back.is_err());
    events.assert_nothing_dispatched();
    assert_eq!(Address::query().count().await?, 1);
    assert_eq!(stored(stored_address.id).await.city.as_deref(), Some("Zilina"));

    db::transaction(async |_tx| run_every_event(&company, &stored_address).await).await?;
    events.assert_dispatched_times::<AddressCreated>(1);
    events.assert_dispatched_times::<AddressUpdated>(1);
    events.assert_dispatched_times::<PrimaryAddressChanged>(2);
    events.assert_dispatched_times::<AddressDeleted>(1);
    Ok(())
}

/// Add a Billing primary, update a stored plain address, promote it, delete the added one.
async fn run_every_event(company: &Company, stored_address: &Address) -> laravel::Result<()> {
    let api = addresses().await?;
    let added = company
        .add_address(sk("A").kind(AddressType::Billing).primary(true))
        .await?;
    api.update(stored_address, AddressData::new("Kosice", "Main 2", "04001", "SK"))
        .await?;
    company.set_primary_address(stored_address).await?;
    api.delete(&added).await?;
    Ok(())
}
