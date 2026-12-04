//! The README's usage example, run as written.

mod common;

use addresses_for_rust_laravel::{AddressData, AddressType, HasAddresses, addresses};
use common::Company;
use laravel::model::create;
use laravel::testing::prelude::*;

#[rustfmt::skip]
#[laravel::test(app = common::create)]
async fn the_readme_example_works(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let company = create!(Company { name: "Acme" }).await?;

    let hq = company
        .add_address(
            AddressData::new("Bratislava", "Hlavná 1", "811 01", "sk")
                .name("HQ")
                .kind(AddressType::Billing)
                .primary(true),
        )
        .await?;

    company.new_address()
        .kind(AddressType::Shipping)
        .city("Košice").street("Mlynská 2").postal_code("040 01").country("SK")
        .save().await?;

    let billing = company.primary_address_of(AddressType::Billing).await?;
    assert_eq!(billing.map(|address| address.id), Some(hq.id));
    assert_eq!(hq.formatted(", "), "HQ, Hlavná 1, 811 01 Bratislava, SK");

    company.address_book().delete(&hq).await?;          // trashed: AddressDeleted
    assert!(company.primary_address_of(AddressType::Billing).await?.is_none());

    addresses().await?.restore(&hq).await?;             // back, as the primary again
    assert!(company.primary_address_of(AddressType::Billing).await?.is_some());
    Ok(())
}
