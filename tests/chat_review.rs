//! The claude.ai chat review findings (2026-12-15), pinned.

mod common;

use addresses_for_rust_laravel::{Address, ModelRef, RefKey};

/// The fixtures are integer-keyed, as the other integer-build tests.
#[cfg(not(any(feature = "ulid-keys", feature = "uuid-keys")))]
mod integer_keys {
    use addresses_for_rust_laravel::models::scopes;
    use addresses_for_rust_laravel::{AddressesApi, AddressesError, HasAddresses, addresses};
    use laravel::db::{self, col};
    use laravel::model::create;
    use laravel::testing::prelude::*;

    use crate::common::{self, Company, sk};

    #[laravel::test(app = common::create)]
    async fn f2_the_fake_forgets_a_force_deleted_address_like_the_real_action(app: Application) -> laravel::Result<()> {
        let company = create!(Company { name: "Acme" }).await?;
        let fake = common::faked(&app);
        let owner = company.address_owner();
        let address = fake.add(&owner, sk("Gone")).await?;

        fake.force_delete(&address).await?;
        fake.assert_deleted(Some(&address));
        assert!(fake.all(&owner).await?.is_empty());
        assert!(matches!(fake.restore(&address).await, Err(AddressesError::NotFound(id)) if id == address.id));
        assert!(matches!(fake.force_delete(&address).await, Err(AddressesError::NotFound(id)) if id == address.id));
        assert!(fake.all(&owner).await?.is_empty());
        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn f3_the_fake_shows_a_stored_trashed_row_it_restored(app: Application) -> laravel::Result<()> {
        let company = create!(Company { name: "Acme" }).await?;
        let primary = company.add_address(sk("Stored").primary(true)).await?;
        addresses().await?.delete(&primary).await?;

        let fake = common::faked(&app);
        let owner = company.address_owner();
        assert!(fake.restore(&primary).await?);
        let all = fake.all(&owner).await?;
        assert_eq!(
            all.iter().map(|address| address.id).collect::<Vec<_>>(),
            vec![primary.id]
        );
        assert_eq!(
            fake.primary(&owner, None).await?.map(|address| address.id),
            Some(primary.id)
        );
        Ok(())
    }

    #[laravel::test(app = common::create)]
    async fn f4_a_restore_of_a_live_or_gone_row_writes_nothing(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let company = create!(Company { name: "Acme" }).await?;
        let api = addresses().await?;
        let live = company.add_address(sk("Live").primary(true)).await?;
        let events = laravel::event::fake();
        assert!(!api.restore(&live).await?);
        events.assert_nothing_dispatched();

        let gone = company.add_address(sk("Gone")).await?;
        api.force_delete(&gone).await?;
        assert!(matches!(api.restore(&gone).await, Err(AddressesError::NotFound(id)) if id == gone.id));
        Ok(())
    }

    #[laravel::test(app = common::create_verbatim_countries)]
    async fn f5_in_country_works_in_a_join_with_another_country_column(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let company = create!(Company { name: "Acme" }).await?;
        company.add_address(sk("Bratislava")).await?;
        db::default_connection()?
            .query(db::sqlx::AssertSqlSafe(
                "insert into regions (country_iso) values ('SK')",
            ))
            .statement()
            .await?;

        let found = db::table("addresses")
            .join("regions", col("regions.country_iso").eq(col("addresses.country_iso")))
            .filter(scopes::in_country("sk"))
            .count()
            .await?;
        assert_eq!(found, 1);
        Ok(())
    }
}

#[test]
#[should_panic(expected = "can't key an address to")]
fn f6_the_factory_refuses_an_owner_key_this_build_cant_store() {
    // An integer build can't store "05"; a UUID or ULID build can't store 5.
    let key = if cfg!(any(feature = "ulid-keys", feature = "uuid-keys")) {
        RefKey::Int(5)
    } else {
        RefKey::String("05".to_owned())
    };
    let _ = Address::factory().for_owner(&ModelRef::new("company", key));
}
